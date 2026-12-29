//! A draw as the form asks for it, read and checked.
use std::ops::RangeInclusive;

use runique::{
    prelude::{serde_json::Value, *},
    translation::{Lang, t, tf},
};

use crate::entry_conditions::{EntryCondition, usable_conditions};
use base_web::response::Failure;
use base_writing::{
    format::is_discord_id,
    sent_values::{cut_text, is_truthy, length, text, whole_in},
};

const WINNERS: RangeInclusive<i32> = 1..=20;
/// In minutes: a year.
const DURATION: RangeInclusive<i32> = 1..=525_600;
const LONGEST_PRIZE: usize = 200;
const LONGEST_DESCRIPTION: usize = 2000;
const LONGEST_ITEM_ID: usize = 100;

pub(super) fn bad_request(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

/// A draw as asked, once checked.
pub(super) struct Asked<'a> {
    pub prize: &'a str,
    pub description: Option<&'a str>,
    pub channel_id: &'a str,
    pub winners: i32,
    pub minutes: i32,
    pub item_id: Option<&'a str>,
    /// `None` when none were sent: the draw takes those of the server.
    pub conditions: Option<Vec<EntryCondition<'a>>>,
}

impl<'a> Asked<'a> {
    /// What the form holds, or why it can't start a draw. The limits are told in the
    /// language of the server, `lang`.
    pub fn read(sent: &'a Value, lang: Lang) -> Result<Self, Failure> {
        let is_number = |name: &str| sent.get(name).is_some_and(Value::is_number);
        let prize = sent.get("prize").filter(|prize| is_truthy(prize));
        let channel_id = sent.get("channelId").and_then(Value::as_str);
        let (Some(prize), Some(channel_id), true, true) = (
            prize.and_then(Value::as_str),
            channel_id,
            is_number("winnerCount"),
            is_number("durationMinutes"),
        ) else {
            return Err(bad_request(&t("api.giveaway_fields_missing")));
        };
        if !is_discord_id(channel_id) {
            return Err(bad_request(&t("api.discord_channel_invalid")));
        }
        let conditions = match sent.get("conditions") {
            None | Some(Value::Null) => None,
            // Left out instead, the draw would open wider than what the page shows.
            Some(sent) => match usable_conditions(sent) {
                (conditions, 0) => Some(conditions),
                (_, refused) => {
                    let refused = [refused.to_string()];
                    let why = tf("api.giveaway_conditions_refused", &[&refused[0]]);
                    return Err(bad_request(&why));
                }
            },
        };

        let wrong = |key: &str| bad_request(&lang.get(key));
        let prize = prize.trim();
        if prize.is_empty() || length(prize) > LONGEST_PRIZE {
            return Err(wrong("bot.gvw_err_prize"));
        }
        let winners = whole_in(&sent["winnerCount"], &WINNERS);
        let winners = winners.ok_or_else(|| wrong("bot.gvw_err_winner_count"))?;
        let minutes = whole_in(&sent["durationMinutes"], &DURATION);
        let minutes = minutes.ok_or_else(|| wrong("bot.gvw_err_duration"))?;
        let description = text(sent.get("description"));
        if length(description) > LONGEST_DESCRIPTION {
            return Err(wrong("bot.gvw_err_description"));
        }
        let item_id = cut_text(text(sent.get("rpgItemId")), LONGEST_ITEM_ID);
        Ok(Self {
            prize,
            description: Some(description).filter(|text| !text.is_empty()),
            channel_id,
            winners,
            minutes,
            item_id: Some(item_id).filter(|id| !id.is_empty()),
            conditions,
        })
    }
}
