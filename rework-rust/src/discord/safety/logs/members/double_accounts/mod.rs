//! Whether a newcomer looks like somebody's second account (`dcDetectionService.ts`,
//! `analyzeMemberJoin`): the staff is told why, and the surest ones are set apart.
mod alert;
mod habits;
mod lookalikes;
mod sponsor;

use std::collections::BTreeMap;

use runique::{
    chrono::TimeDelta,
    prelude::{serde_json::json, *},
};

use super::{
    invitations::Invite,
    profiles::{self, Added, of_member},
};
use crate::messages::lang_of;
use base_database::db::now;
use base_discord::server_content::server::{Member, User};
use base_writing::{format::created_at_of_id, sent_values::date_in};
use entities_protection::dc_detection_sample as sample;
use entities_servers::member_profile as profile;
use guild_core::network::data_server;
use guild_members::double_accounts::evidence::{Judged, Raised, Signal, judged};

/// Between two alerts about the same member.
const QUIET_FOR: TimeDelta = TimeDelta::hours(24);

/// Who is looked into.
struct Newcomer<'a> {
    db: &'a ADb,
    guild_id: &'a str,
    /// The server its members are kept under.
    data_id: &'a str,
    user_id: &'a str,
    user: &'a User,
    created_at: NaiveDateTime,
    joined_at: Option<NaiveDateTime>,
}

/// Once their arrival is saved: how many times they came counts.
pub async fn examine(db: &ADb, guild: u64, member: &Member, invite: Option<&Invite>) {
    // A bot is nobody's second account.
    if member.user.bot {
        return;
    }
    if let Err(error) = look_into(db, guild, member, invite).await {
        tracing::error!(%error, guild, member = member.id(), "double compte non recherché");
    }
}

async fn look_into(
    db: &ADb,
    guild: u64,
    member: &Member,
    invite: Option<&Invite>,
) -> Result<(), DbErr> {
    let (guild_id, user_id) = (guild.to_string(), member.id());
    let data_id = data_server(db, &guild_id).await;
    let known = search!(profile::Entity => GuildId eq data_id.as_str(), UserId eq user_id);
    let alerted_at = known
        .first(db)
        .await?
        .and_then(|known| known.last_dc_alert_at);
    if alerted_at.is_some_and(|at| now() - at < QUIET_FOR) {
        return Ok(());
    }
    let newcomer = Newcomer {
        db,
        guild_id: &guild_id,
        data_id: &data_id,
        user_id,
        user: &member.user,
        created_at: created_at_of_id(user_id).unwrap_or_else(now),
        joined_at: member.joined_at.as_deref().and_then(date_in),
    };
    let mut raised = Raised::default();
    if let Some(invite) = invite {
        sponsor::look(&newcomer, invite, &mut raised).await?;
    }
    lookalikes::look(&newcomer, &mut raised).await?;
    habits::look(&newcomer, &mut raised).await?;

    let lang = lang_of(db, guild).await;
    let Some(judged) = judged(db, &guild_id, lang, user_id, raised).await? else {
        return Ok(());
    };
    keep(&newcomer, member, &judged).await;
    alert::tell_staff(db, &guild_id, lang, member, &judged).await;
    alert::set_apart(db, &guild_id, lang, member, judged.total).await;
    Ok(())
}

/// The staff is told all the same when it can't be written.
async fn keep(newcomer: &Newcomer<'_>, member: &Member, judged: &Judged) {
    let (db, guild_id) = (newcomer.db, newcomer.guild_id);
    let score = i32::try_from(judged.total).unwrap_or(i32::MAX);
    let row = profiles::ActiveModel {
        is_suspected_dc: Set(true),
        dc_score: Set(Some(score)),
        last_dc_alert_at: Set(Some(now())),
        ..of_member(guild_id, member)
    };
    if let Err(error) = profiles::save(db, guild_id, row, Added::default()).await {
        tracing::warn!(%error, guild_id, member = member.id(), "suspicion non enregistrée");
    }

    // What the staff will decide of it teaches the next detections.
    let mut strongest: BTreeMap<&str, i64> = BTreeMap::new();
    for signal in &judged.signals {
        let score = strongest.entry(signal.kind).or_insert(signal.score);
        *score = Ord::max(*score, signal.score);
    }
    let row = sample::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(newcomer.data_id.to_string()),
        user_id: Set(member.id().to_string()),
        alt_user_id: Set(judged.alts.first().cloned()),
        score: Set(score),
        features: Set(json!({
            "signals": strongest,
            "distinctFamilies": judged.families,
            "score": judged.total,
        })),
        created_at: Set(now()),
        ..Default::default()
    };
    let saved = sample::Entity::insert(row).exec_without_returning(db).await;
    if let Err(error) = saved {
        tracing::warn!(%error, guild_id, member = member.id(), "détection non gardée");
    }
}

fn about(kind: &'static str, score: i64, other: &str, label: String) -> Signal {
    Signal {
        kind,
        label,
        score,
        matched_user_id: Some(other.to_string()),
        detail: None,
    }
}

/// The first signal that names `other`: what confirms it adds to it.
fn first_about<'a>(raised: &'a mut Raised, other: &str) -> Option<&'a mut Signal> {
    let mut signals = raised.signals.iter_mut();
    signals.find(|signal| signal.matched_user_id.as_deref() == Some(other))
}

fn strengthen(raised: &mut Raised, other: &str, more: i64) {
    if let Some(signal) = first_about(raised, other) {
        signal.score += more;
    }
}
