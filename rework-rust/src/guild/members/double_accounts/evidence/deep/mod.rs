//! How two accounts live: what they write and when, how they connect, when they talk.
// Bot: dc/index.ts, `runDeepAnalysis`.
mod alike;
mod compared;
mod habits;
mod technical;
mod voice;

use runique::chrono::TimeDelta;
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use self::alike::correlation;
use super::{Place, signals::Signal};
use base_database::db::now;
use entities_measures::member_daily_stat::{Column, Entity};
use guild_moderation::bot_texts::said;

/// The accounts compared to the one looked into.
const MOST_ALTS: usize = 8;
/// How far back the messages, the days and the calls are read.
const DAYS_BACK: i64 = 45;

pub(super) async fn signals(
    db: &ADb,
    place: Place<'_>,
    user_id: &str,
    alts: &[String],
) -> Result<Vec<Signal>, DbErr> {
    let others = alts.iter().map(String::as_str);
    let others: Vec<&str> = others.filter(|alt| *alt != user_id).collect();
    let others = &others[..others.len().min(MOST_ALTS)];
    if others.is_empty() {
        return Ok(Vec::new());
    }
    let accounts: Vec<&str> = std::iter::once(user_id)
        .chain(others.iter().copied())
        .collect();
    let since = now() - TimeDelta::days(DAYS_BACK);
    let Place {
        guild_id,
        data_id,
        lang,
    } = place;
    let (habits, answers, sessions, days) = tokio::try_join!(
        habits::of(db, guild_id, &accounts, since),
        technical::answers_of(db, guild_id, &accounts),
        voice::sessions_of(db, data_id, &accounts, since),
        days_of(db, guild_id, &accounts, since),
    )?;

    let mut signals = Vec::new();
    if let Some(own) = habits.get(user_id) {
        for other in others {
            if let Some(other) = habits.get(*other) {
                signals.extend(compared::signals(lang, own, other));
            }
        }
    }
    signals.extend(technical::signals(lang, &answers, user_id, others));
    signals.extend(voice::signals(lang, &sessions, user_id, others));
    signals.extend(same_days(lang, &days, user_id, others));
    Ok(signals)
}

/// The messages of each account, by day.
type Days = HashMap<String, HashMap<String, i32>>;

async fn days_of(
    db: &ADb,
    guild_id: &str,
    accounts: &[&str],
    since: NaiveDateTime,
) -> Result<Days, DbErr> {
    let rows: Vec<(String, String, i32)> = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::UserId.is_in(accounts.iter().copied()))
        .filter(Column::DateKey.gte(since.format("%Y-%m-%d").to_string()))
        .select_only()
        .columns([Column::UserId, Column::DateKey, Column::MessagesCount])
        .into_tuple()
        .all(db)
        .await?;
    let mut days = Days::new();
    for (user_id, day, messages) in rows {
        days.entry(user_id).or_default().insert(day, messages);
    }
    Ok(days)
}

/// Accounts that write a lot on the same days, and little on the same others.
fn same_days(lang: Lang, days: &Days, user_id: &str, others: &[&str]) -> Vec<Signal> {
    const FEWEST_DAYS: usize = 10;
    const ALIKE: f64 = 0.8;

    let enough = |user_id: &str| days.get(user_id).filter(|days| days.len() >= FEWEST_DAYS);
    let Some(own) = enough(user_id) else {
        return Vec::new();
    };
    others
        .iter()
        .filter_map(|other| {
            let theirs = enough(other)?;
            let either: HashSet<&String> = own.keys().chain(theirs.keys()).collect();
            let messages = |of: &HashMap<String, i32>| -> Vec<f64> {
                let of_day = |day: &&String| f64::from(of.get(*day).copied().unwrap_or(0));
                either.iter().map(of_day).collect()
            };
            let alike = correlation(&messages(own), &messages(theirs));
            (alike >= ALIKE).then(|| {
                let percent = (alike * 100.0).round().to_string();
                let about = [
                    ("user", format!("<@{other}>")),
                    ("percent", percent),
                    ("corr", format!("{alike:.3}")),
                    ("days", either.len().to_string()),
                ];
                let score = (alike - ALIKE) / 0.2 * 20.0;
                signal(lang, "daily_pattern", score, "y6_dc_daily", other, &about)
            })
        })
        .collect()
}

/// The signal `kind` about the account `other`, in the words `{words}_label` and
/// `{words}_detail` of the bot.
fn signal(
    lang: Lang,
    kind: &'static str,
    score: f64,
    words: &str,
    other: &str,
    about: &[(&str, String)],
) -> Signal {
    let about: Vec<(&str, &str)> = about
        .iter()
        .map(|(name, value)| (*name, &**value))
        .collect();
    Signal {
        kind,
        label: said(lang, &format!("{words}_label"), &about),
        score: score.round() as i64,
        matched_user_id: Some(other.to_string()),
        detail: Some(said(lang, &format!("{words}_detail"), &about)),
    }
}
