//! A member who gets toxic messages again and again: from one author in a short while,
//! or over days, from one or several.
// Bot: aegisModules.ts, `raiseHarassment`, `checkLongHarassment`; aegisSignals.ts,
// `tallyTargeting`.
use runique::{chrono::TimeDelta, prelude::*};

use crate::aegis::{
    cards::{self, LongHarassment},
    found::Found,
    signals::is_reached,
};
use base_database::db::now;
use base_web::response::Failure;
use entities_protection::aegis_detection::{ActiveModel, Entity};
use guild_automod::aegis::detections::{
    evidence::{capture, with_excerpt},
    sanctioned::Judged,
};
use guild_moderation::{
    applied_sanctions::{Deed, Person},
    bot_texts::said,
};

/// How many messages show the exchange under way.
const CONTEXT: usize = 20;
/// How many of the messages are shown on the card.
const SHOWN: usize = 5;
const MOST_READ: u64 = 500;

/// Each once, in their order.
fn proofs(links: impl IntoIterator<Item = Option<String>>) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for link in links.into_iter().flatten() {
        if !link.is_empty() && !kept.contains(&link) {
            kept.push(link);
        }
    }
    kept
}

/// `count` toxic messages of the author to `target_id` in a short while.
pub async fn raise(found: &Found<'_>, target_id: &str, count: usize) -> Result<(), Failure> {
    let Found {
        db,
        job,
        settings,
        lang,
    } = *found;
    let (guild_id, author_id) = (job.guild_id.as_str(), job.author_id.as_str());
    let since = now() - TimeDelta::minutes(settings.harassment_window_min.into());
    let recent = search!(Entity =>
        GuildId eq guild_id,
        Kind eq "TOXIC",
        AuthorId eq author_id,
        TargetUserId eq target_id,
        CreatedAt gte since,
        desc CreatedAt,
    );
    let recent = recent.limit(SHOWN as u64).all(db).await?;
    let message_id = job.message_id.as_deref();
    let evidence = capture(db, guild_id, &job.channel_id, message_id, CONTEXT).await;
    let of_each = recent.iter().map(|toxic| toxic.evidence_url.clone());
    let links = proofs([evidence.clone()].into_iter().chain(of_each));

    let mut sanction_id = None;
    let mut is_silenced = false;
    // The staff decides for a member left alone by the filters.
    if settings.harassment_action == "TIMEOUT" && !job.is_exempt {
        let count = count.to_string();
        let values = [("userId", target_id), ("count", &count)];
        let reason = said(lang, "y2_ag_harassment_reason", &values);
        let judged = Judged {
            db,
            guild_id,
            author_id,
            reason: &with_excerpt(&reason, Some(&job.excerpt)),
            moderator: &Person::bot().await?,
        };
        let lasts = TimeDelta::minutes(settings.timeout_minutes.into());
        let done = judged.sanction(Some(Deed::TimeOut { lasts }), &links).await;
        is_silenced = done.action == "TIMEOUT";
        sanction_id = done.sanction_id;
    }

    let rule = said(lang, "y2_ag_rule_harassment", &[]);
    found.trigger(
        author_id,
        &rule,
        if is_silenced { "TIMEOUT" } else { "LOG" },
    );
    let (action, status) = if is_silenced {
        ("TIMEOUT", "AUTO")
    } else {
        ("ALERT", "PENDING")
    };
    let row = ActiveModel {
        kind: Set("HARASSMENT".to_string()),
        target_user_id: Set(Some(target_id.to_string())),
        excerpt: Set(Some(job.excerpt.clone())),
        action: Set(action.to_string()),
        status: Set(status.to_string()),
        sanction_id: Set(sanction_id),
        evidence_url: Set(evidence),
        ..found.row()
    };
    let detection = found.write(row).await?;
    let excerpts: Vec<String> = recent
        .into_iter()
        .filter_map(|toxic| toxic.excerpt)
        .collect();
    let body = cards::harassment(&detection, count, &excerpts, lang);
    let channel = settings.review_channel_id.as_deref();
    cards::post(db, channel, &detection, body, false, lang).await;
    Ok(())
}

/// All that targeted `target_id` for days, whoever wrote it, read from the detections: a
/// restart changes nothing. It starts again after each alert, and the staff decides.
pub async fn look_further(found: &Found<'_>, target_id: &str) -> Result<(), DbErr> {
    let Found {
        db,
        job,
        settings,
        lang,
    } = *found;
    let guild_id = job.guild_id.as_str();
    let start = now() - TimeDelta::days(settings.harassment_long_days.into());
    let last_alert = search!(Entity =>
        GuildId eq guild_id,
        Kind eq "HARASSMENT",
        TargetUserId eq target_id,
        CreatedAt gte start,
        desc CreatedAt,
    );
    let last_alert = last_alert.first(db).await?;
    let since = last_alert.map_or(start, |alert| alert.created_at);
    let toxic = search!(Entity =>
        GuildId eq guild_id,
        Kind eq "TOXIC",
        TargetUserId eq target_id,
        AuthorId ne target_id,
        Status ne "DISMISSED",
        CreatedAt gt since,
        desc CreatedAt,
    );
    let toxic = toxic.limit(MOST_READ).all(db).await?;
    if !is_reached(toxic.len(), settings.harassment_long_threshold) {
        return Ok(());
    }
    let Some(oldest) = toxic.last() else {
        return Ok(());
    };
    let mut authors: Vec<(String, usize)> = Vec::new();
    for one in &toxic {
        match authors.iter_mut().find(|(id, _)| *id == one.author_id) {
            Some((_, count)) => *count += 1,
            None => authors.push((one.author_id.clone(), 1)),
        }
    }
    authors.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    let author_id = authors[0].0.clone();
    let is_group = authors.len() > 1;

    let message_id = job.message_id.as_deref();
    let evidence = capture(db, guild_id, &job.channel_id, message_id, CONTEXT).await;
    let row = ActiveModel {
        author_id: Set(author_id.clone()),
        target_user_id: Set(Some(target_id.to_string())),
        kind: Set("HARASSMENT".to_string()),
        excerpt: Set(Some(job.excerpt.clone())),
        action: Set("ALERT".to_string()),
        status: Set("PENDING".to_string()),
        evidence_url: Set(evidence),
        ..found.row()
    };
    let detection = found.write(row).await?;
    let rule = if is_group {
        "y2_ag_rule_group"
    } else {
        "y2_ag_rule_repeated"
    };
    found.trigger(&author_id, &said(lang, rule, &[]), "LOG");

    let shown = &toxic[..Ord::min(toxic.len(), SHOWN)];
    let long = LongHarassment {
        count: toxic.len(),
        authors,
        since: oldest.created_at,
        excerpts: shown.iter().filter_map(|one| one.excerpt.clone()).collect(),
        proofs: proofs(shown.iter().map(|one| one.evidence_url.clone())),
    };
    let body = cards::long_harassment(&detection, &long, lang);
    let channel = settings.review_channel_id.as_deref();
    cards::post(db, channel, &detection, body, false, lang).await;
    let (count, authors) = (long.count, long.authors.len());
    tracing::info!(
        guild_id,
        target_id,
        count,
        authors,
        "harcèlement sur la durée signalé"
    );
    Ok(())
}
