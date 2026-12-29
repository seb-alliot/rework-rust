//! Two accounts that use the same voice channels and are never in one at the same time.
// Bot: dc/voiceSignals.ts.
use runique::chrono::TimeDelta;
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use super::{DAYS_BACK, signal};
use crate::double_accounts::evidence::signals::Signal;
use base_database::db::now;
use entities_protection::dc_voice_session::{Column, Entity};
use guild_moderation::bot_texts::said;

const FEWEST_SESSIONS: usize = 3;
const MOST_SESSIONS: usize = 500;

pub(super) struct Session {
    channel_id: String,
    joined_at: NaiveDateTime,
    left_at: Option<NaiveDateTime>,
}

/// Those of each account, from the oldest.
pub(super) async fn sessions_of(
    db: &ADb,
    data_id: &str,
    accounts: &[&str],
    since: NaiveDateTime,
) -> Result<HashMap<String, Vec<Session>>, DbErr> {
    let rows: Vec<(String, String, NaiveDateTime, Option<NaiveDateTime>)> = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.is_in(accounts.iter().copied()))
        .filter(Column::JoinedAt.gte(since))
        .order_by_asc(Column::JoinedAt)
        .select_only()
        .columns([
            Column::UserId,
            Column::ChannelId,
            Column::JoinedAt,
            Column::LeftAt,
        ])
        .into_tuple()
        .all(db)
        .await?;
    let mut sessions: HashMap<String, Vec<Session>> = HashMap::new();
    for (user_id, channel_id, joined_at, left_at) in rows {
        let of_account = sessions.entry(user_id).or_default();
        if of_account.len() < MOST_SESSIONS {
            of_account.push(Session {
                channel_id,
                joined_at,
                left_at,
            });
        }
    }
    Ok(sessions)
}

pub(super) fn signals(
    lang: Lang,
    sessions: &HashMap<String, Vec<Session>>,
    user_id: &str,
    others: &[&str],
) -> Vec<Signal> {
    let enough = |user_id: &str| {
        let of_account = sessions.get(user_id)?;
        (of_account.len() >= FEWEST_SESSIONS).then_some(of_account)
    };
    let Some(own) = enough(user_id) else {
        return Vec::new();
    };
    let own_channels: HashSet<&str> = own.iter().map(|session| &*session.channel_id).collect();
    let ends_at = now();
    let overlap = |a: &Session, b: &Session| {
        a.joined_at < b.left_at.unwrap_or(ends_at) && b.joined_at < a.left_at.unwrap_or(ends_at)
    };
    others
        .iter()
        .filter_map(|other| {
            let theirs = enough(other)?;
            let their_channels: HashSet<&str> =
                theirs.iter().map(|session| &*session.channel_id).collect();
            let shared = own_channels.intersection(&their_channels).count();
            let were_together = || own.iter().any(|a| theirs.iter().any(|b| overlap(a, b)));
            if shared == 0 || were_together() {
                return None;
            }
            let relays = own.iter().filter(|a| is_relayed(a, theirs)).count();
            let count = relays.to_string();
            let told = |key: &str| {
                if relays == 0 {
                    return String::new();
                }
                said(lang, key, &[("count", &count)])
            };
            let about = [
                ("user", (*other).to_string()),
                ("relays", told("y5_voiceSignals_label_relays")),
                ("channels", shared.to_string()),
                ("days", DAYS_BACK.to_string()),
                ("handoffs", told("y5_voiceSignals_detail_handoffs")),
            ];
            let score = (30 + relays * 8).min(50) as f64;
            let words = "y5_voiceSignals";
            Some(signal(
                lang,
                "voice_alternation",
                score,
                words,
                other,
                &about,
            ))
        })
        .collect()
}

/// Whether the other account came in the channel as this one left it.
fn is_relayed(session: &Session, theirs: &[Session]) -> bool {
    const JUST_BEFORE: TimeDelta = TimeDelta::seconds(30);
    const SOON_AFTER: TimeDelta = TimeDelta::seconds(120);

    let Some(left_at) = session.left_at else {
        return false;
    };
    let relayed = left_at - JUST_BEFORE..=left_at + SOON_AFTER;
    theirs
        .iter()
        .any(|other| other.channel_id == session.channel_id && relayed.contains(&other.joined_at))
}
