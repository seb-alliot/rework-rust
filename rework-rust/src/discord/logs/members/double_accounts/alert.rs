//! What the staff is told of a member who looks like a second account, and the role that
//! sets the surest ones apart.
use std::cmp::Reverse;

use runique::{prelude::*, translation::Lang};

use crate::members::{made_ago, member_count};
use base_database::db::{now, read_column};
use base_discord::{
    members::roles,
    requests::messages::{
        Embed, Message,
        components::{Button, Component, Style},
    },
    server_content::server::{self, Member},
};
use base_discord_people::identities::{account_avatar, usual_avatar};
use base_writing::{format::iso_date, sent_values::cut_text};
use discord_shared::language::{said, said_with};
use entities_servers::guild;
use guild_discord_logs::event_channel;
use guild_members::double_accounts::evidence::Judged;
use guild_moderation::asked_verifications::delivery::managers_of;
use member_notifications::{
    kinds::ACCOUNTS_DETECTED,
    sending::{Notice, Severity, Ways, send_to_each},
};

const EVENT: &str = "alt_detection";
const PAGE: &str = "/security/accounts/detections";
const PICTURE: u16 = 256;
const RED: u32 = 0xed_4245;
const ORANGE: u32 = 0xff_a500;
const YELLOW: u32 = 0xfe_e75c;
/// Out of 100.
const SURE: i64 = 75;
const MOST_REASONS: usize = 8;
/// Discord refuses a longer field, and the alert with it.
const LONGEST_VALUE: usize = 1024;
const MOST_ALTS: usize = 40;
/// For a server Discord says nothing of.
const USUAL_SIZE: i64 = 500;

fn text(lang: Lang, name: &str) -> String {
    said(lang, &format!("x7_dcdetect_{name}"))
}

fn text_with(lang: Lang, name: &str, values: &[(&str, &str)]) -> String {
    said_with(lang, &format!("x7_dcdetect_{name}"), values)
}

pub(super) async fn tell_staff(
    db: &ADb,
    guild_id: &str,
    lang: Lang,
    member: &Member,
    judged: &Judged,
) {
    let size = member_count(guild_id).await.unwrap_or(USUAL_SIZE);
    let alert = alert(lang, member, judged, size);
    event_channel::publish(db, guild_id, EVENT, None, alert).await;

    let managers = managers_of(db, guild_id).await.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, "staff non lu, double compte non signalé");
        Vec::new()
    });
    let title = text(lang, "notif_title");
    let message = text_with(lang, "notif_message", &[("tag", &member.user.tag())]);
    let notice = Notice {
        guild_id,
        user_id: "",
        kind: &ACCOUNTS_DETECTED,
        title: &title,
        message: &message,
        severity: Severity::Warning,
        link: Some(PAGE),
        actor_id: None,
        data: None,
    };
    let managers = managers.iter().map(String::as_str);
    send_to_each(db, managers, &notice, || Ways {
        group_key: Some("security.alt_detected"),
        without_dm: true,
        ..Ways::default()
    })
    .await;
}

/// How serious it is: the larger the server, the lower the score to worry about.
fn severity(score: i64, size: i64) -> (u32, &'static str) {
    let (high, medium) = match size {
        ..100 => (70, 40),
        5001.. => (55, 25),
        _ => (60, 30),
    };
    if score >= high {
        (RED, "sev_high")
    } else if score >= medium {
        (ORANGE, "sev_medium")
    } else {
        (YELLOW, "sev_low")
    }
}

/// With the buttons the module of the double accounts answers.
fn alert(lang: Lang, member: &Member, judged: &Judged, size: i64) -> Message {
    let user_id = member.id();
    let tag = member.user.tag();
    let picture = account_avatar(&member.user, PICTURE);
    let (color, severity) = severity(judged.total, size);
    let score = format!("**{}/100** ({})", judged.total, text(lang, severity));
    let mut fields = vec![
        (text(lang, "field_score"), score, true),
        (text(lang, "field_heuristics"), counted(lang, judged), true),
        (
            text(lang, "field_reliability"),
            reliability(lang, judged),
            true,
        ),
        (text(lang, "field_created"), made_ago(user_id), true),
        (text(lang, "field_reasons"), reasons(judged), false),
        (text(lang, "field_alts"), alts(lang, judged), false),
    ];
    if let Some(learned) = learned(lang, judged) {
        fields.push((text(lang, "field_learned"), learned, false));
    }
    let about = [("tag", tag.as_str()), ("id", user_id)];
    let embed = Embed {
        title: text(lang, "embed_title"),
        color,
        thumbnail: Some(picture.unwrap_or_else(|| usual_avatar(user_id))),
        description: Some(text_with(lang, "embed_description", &about)),
        fields,
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    let other = judged.alts.first().map_or("none", String::as_str);
    let link = Button::new(
        Style::Success,
        format!("dc_validate_{user_id}_{other}"),
        text(lang, "button_link"),
    );
    let dismiss = Button::new(
        Style::Secondary,
        format!("dc_reject_{user_id}"),
        text(lang, "button_false_positive"),
    );
    Message::embed(embed).with_components(vec![Component::buttons(vec![link, dismiss])])
}

fn counted(lang: Lang, judged: &Judged) -> String {
    let count = judged.signals.len();
    let plural = if count > 1 {
        text(lang, "plural_s")
    } else {
        String::new()
    };
    let count = count.to_string();
    let values = [("count", count.as_str()), ("plural", plural.as_str())];
    text_with(lang, "signal_count", &values)
}

/// Families of signals that agree confirm each other.
fn reliability(lang: Lang, judged: &Judged) -> String {
    if judged.families < 2 {
        return text(lang, "one_family");
    }
    let factor = format!("{:.2}", judged.agreement);
    let agreement = text_with(lang, "families_corroboration", &[("factor", &factor)]);
    let count = judged.families.to_string();
    let values = [
        ("count", count.as_str()),
        ("corroboration", agreement.as_str()),
    ];
    text_with(lang, "families", &values)
}

fn reasons(judged: &Judged) -> String {
    let mut signals: Vec<_> = judged.signals.iter().collect();
    signals.sort_by_key(|signal| Reverse(signal.score));
    let signals = signals.into_iter().take(MOST_REASONS);
    let lines = signals.map(|signal| format!("`{}pts` {}", signal.score, signal.label));
    let lines: Vec<String> = lines.collect();
    cut_text(&lines.join("\n"), LONGEST_VALUE).to_string()
}

fn alts(lang: Lang, judged: &Judged) -> String {
    if judged.alts.is_empty() {
        return text(lang, "none_m");
    }
    let named = judged.alts.iter().take(MOST_ALTS);
    let mut named: Vec<String> = named.map(|id| format!("<@{id}>")).collect();
    let others = judged.alts.len() - named.len();
    if others > 0 {
        named.push(format!("+{others}"));
    }
    named.join(", ")
}

/// What the earlier decisions of the staff say of this one.
fn learned(lang: Lang, judged: &Judged) -> Option<String> {
    let opinion = judged.learned.as_ref()?;
    let percent = |part: f64| (part * 100.0).round().to_string();
    let (samples, count) = if opinion.here > 0 {
        ("samples_here", opinion.here)
    } else {
        ("samples_global", opinion.everywhere)
    };
    let samples = text_with(lang, samples, &[("count", &count.to_string())]);
    let heuristic = judged.heuristic.to_string();
    let heuristic = text_with(lang, "heuristic_only", &[("score", &heuristic)]);
    let (likely, share) = (percent(opinion.likely), percent(opinion.share));
    let values = [
        ("probability", likely.as_str()),
        ("confidence", share.as_str()),
        ("samples", samples.as_str()),
        ("heuristic", heuristic.as_str()),
    ];
    Some(text_with(lang, "learned", &values))
}

/// Leaves the surest ones with the role of those who still have to prove who they are.
pub(super) async fn set_apart(db: &ADb, guild_id: &str, lang: Lang, member: &Member, score: i64) {
    const REASON: &str = "Kotbo Quarantine: Auto-quarantined suspect DC (score >= 75)";

    if score < SURE {
        return;
    }
    let chosen = read_column::<guild::Entity, Option<String>>(
        db,
        guild::Column::VerificationRoleId,
        (guild::Column::Id, guild_id),
    )
    .await;
    let role_id = match chosen {
        Ok(chosen) => chosen.flatten().filter(|id| !id.is_empty()),
        Err(error) => {
            tracing::error!(%error, guild_id, "rôle de quarantaine illisible");
            return;
        }
    };
    let Some(role_id) = role_id else {
        return;
    };
    let exists = server::server(guild_id).await.is_ok_and(|server| {
        let mut roles = (*server).iter().flat_map(|server| &server.roles);
        roles.any(|role| role.id == role_id)
    });
    if !exists {
        return;
    }
    let user_id = member.id();
    if let Err(error) = roles::set_all(guild_id, user_id, &[role_id.as_str()], REASON).await {
        tracing::error!(%error, guild_id, user_id, "rôle de quarantaine non posé");
        return;
    }
    tracing::warn!(guild_id, user_id, score, "membre mis en quarantaine");
    let (tag, score) = (member.user.tag(), score.to_string());
    let mention = format!("<@{user_id}>");
    let about = [
        ("member", mention.as_str()),
        ("tag", tag.as_str()),
        ("score", score.as_str()),
        ("role", role_id.as_str()),
    ];
    let embed = Embed {
        title: text(lang, "quarantine_title"),
        color: RED,
        description: Some(text_with(lang, "quarantine_description", &about)),
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    event_channel::publish(db, guild_id, EVENT, None, Message::embed(embed)).await;
}
