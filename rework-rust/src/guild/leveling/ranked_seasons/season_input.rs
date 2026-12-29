//! What the page sends of a season, checked by the rules the bot has for its own tools
//! (`@kotbo/shared`, `seasons/config.ts`).
use runique::chrono::TimeDelta;
use runique::prelude::serde_json::Value;
use runique::{
    prelude::*,
    translation::{current_lang, t},
};

use super::season_rewards::{MOST_COINS, Prize, PrizeList, RANKS, TIERS, Wrong};
use base_database::{db::now, whole_row::whole_row};
use base_web::response::Failure;
use base_writing::{
    format::{grouped_number, is_discord_id},
    sent_values::date_in,
};
use entities_progression::{leveling_season as season, leveling_season::SeasonStatus};

const LONGEST_NAME: usize = 80;
pub(super) const FEWEST_DAYS: i64 = 1;
pub(super) const MOST_DAYS: i64 = 366;

/// A season whose fields are all right.
pub(super) struct SeasonInput {
    pub name: String,
    pub start: NaiveDateTime,
    pub end: NaiveDateTime,
    pub rewards: Vec<Prize>,
    pub tiers: Vec<Prize>,
    pub top_role_id: Option<String>,
    pub announce_channel_id: Option<String>,
    pub renews: bool,
    pub reminds: bool,
}

/// Refuses with the text the page has for `code`, each `{hole}` filled.
fn refused(code: &str, text: &str, holes: &[(&str, i64)]) -> Failure {
    let lang = current_lang();
    let text = t(&format!("dashboard.{text}")).into_owned();
    let why = holes.iter().fold(text, |text, (hole, number)| {
        text.replace(
            &format!("{{{hole}}}"),
            &grouped_number(*number, lang.code()),
        )
    });
    Failure::refused_with(StatusCode::BAD_REQUEST, &why, Some(code))
}

fn wrong_reward(wrong: Wrong) -> Failure {
    match wrong {
        Wrong::NotAList | Wrong::From => refused(
            "sea_bad_reward_rank",
            "sea_error_reward_rank",
            &[("max", RANKS.highest)],
        ),
        Wrong::TooMany => refused(
            "sea_too_many_rewards",
            "sea_error_reward_too_many",
            &[("max", RANKS.most as i64)],
        ),
        Wrong::Twice => refused("sea_duplicate_rank", "sea_error_reward_duplicate", &[]),
        Wrong::Role | Wrong::Coins | Wrong::Empty => wrong_gift(wrong),
    }
}

fn wrong_tier(wrong: Wrong) -> Failure {
    match wrong {
        Wrong::NotAList | Wrong::From => refused(
            "sea_bad_tier_xp",
            "sea_error_tier_xp",
            &[("max", TIERS.highest)],
        ),
        Wrong::TooMany => refused(
            "sea_too_many_tiers",
            "sea_error_tier_too_many",
            &[("max", TIERS.most as i64)],
        ),
        Wrong::Twice => refused("sea_duplicate_tier", "sea_error_tier_duplicate", &[]),
        Wrong::Role | Wrong::Coins | Wrong::Empty => wrong_gift(wrong),
    }
}

/// What a reward gives is said the same way for a rank and for an amount of XP.
fn wrong_gift(wrong: Wrong) -> Failure {
    match wrong {
        Wrong::Role => refused("sea_bad_reward_role", "sea_error_reward_role", &[]),
        Wrong::Coins => refused(
            "sea_bad_reward_coins",
            "sea_error_reward_coins",
            &[("max", MOST_COINS)],
        ),
        _ => refused("sea_empty_reward", "sea_error_reward_empty", &[]),
    }
}

impl SeasonInput {
    /// A new season.
    pub fn read(sent: &Value) -> Result<Self, Failure> {
        let (name, start, end) = schedule(sent)?;
        let rewards = |list: &PrizeList, field: &str| list.read(sent.get(field));
        Ok(Self {
            name,
            start,
            end,
            rewards: rewards(&RANKS, "rewards").map_err(wrong_reward)?,
            tiers: rewards(&TIERS, "tiers").map_err(wrong_tier)?,
            top_role_id: named(sent, "topRoleId", "sea_bad_top_role")?,
            announce_channel_id: named(sent, "announceChannelId", "sea_bad_announce_channel")?,
            renews: sent.get("autoRenew") == Some(&Value::Bool(true)),
            reminds: sent.get("remindBeforeEnd") == Some(&Value::Bool(true)),
        })
    }

    /// `current` with what is sent. A season under way keeps its start: the experience of
    /// the members was read then.
    pub fn changed(current: &season::Model, sent: &Value) -> Result<Self, Failure> {
        let mut whole = whole_row(current);
        whole["rewards"] = RANKS
            .written(&RANKS.stored(current.rewards.as_ref()))
            .into();
        whole["tiers"] = TIERS.written(&TIERS.stored(current.tiers.as_ref())).into();
        let is_active = current.status == SeasonStatus::Active;
        for (field, value) in sent.as_object().into_iter().flatten() {
            if !(is_active && field == "startDate") {
                whole[field.as_str()] = value.clone();
            }
        }
        Self::read(&whole)
    }

    /// The columns it writes, all but the start.
    pub fn columns(&self) -> season::ActiveModel {
        season::ActiveModel {
            name: Set(self.name.clone()),
            end_date: Set(self.end),
            rewards: Set(Some(RANKS.written(&self.rewards).into())),
            tiers: Set(Some(TIERS.written(&self.tiers).into())),
            top_role_id: Set(self.top_role_id.clone()),
            announce_channel_id: Set(self.announce_channel_id.clone()),
            auto_renew: Set(self.renews),
            remind_before_end: Set(self.reminds),
            ..Default::default()
        }
    }
}

/// The name and the dates. A start already past is fine, the season opens at once; an end
/// already past isn't: it would close having ranked nothing.
fn schedule(sent: &Value) -> Result<(String, NaiveDateTime, NaiveDateTime), Failure> {
    let name = sent
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if name.is_empty() || name.encode_utf16().count() > LONGEST_NAME {
        let most = [("max", LONGEST_NAME as i64)];
        return Err(refused("sea_bad_name", "sea_error_name", &most));
    }
    let date = |field: &str| sent.get(field).and_then(Value::as_str).and_then(date_in);
    let (Some(start), Some(end)) = (date("startDate"), date("endDate")) else {
        return Err(refused("sea_bad_date", "sea_error_date", &[]));
    };
    if end <= start {
        let code = "sea_end_before_start";
        return Err(refused(code, "sea_error_end_before_start", &[]));
    }
    if end <= now() {
        return Err(refused("sea_end_in_past", "sea_error_end_in_past", &[]));
    }
    // The form goes from 00:00 to 23:59:59: a season of a single day counts for one.
    let second = TimeDelta::seconds(1);
    let lasts = end - start + second;
    if lasts < TimeDelta::days(FEWEST_DAYS) || lasts > TimeDelta::days(MOST_DAYS) + second {
        let bounds = [("min", FEWEST_DAYS), ("max", MOST_DAYS)];
        return Err(refused("sea_bad_duration", "sea_error_duration", &bounds));
    }
    Ok((name.to_string(), start, end))
}

/// What a field names on Discord; `None` when it names nothing.
fn named(sent: &Value, field: &str, code: &str) -> Result<Option<String>, Failure> {
    let id = sent.get(field).and_then(Value::as_str).unwrap_or("").trim();
    if id.is_empty() {
        Ok(None)
    } else if is_discord_id(id) {
        Ok(Some(id.to_string()))
    } else {
        Err(Failure::named(StatusCode::BAD_REQUEST, code, &[]))
    }
}
