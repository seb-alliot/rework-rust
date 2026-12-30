//! A draw as the form or the command asks for it, read and checked.
use std::ops::RangeInclusive;

use runique::{
    prelude::{
        serde_json::{Map, Value},
        *,
    },
    translation::{Lang, t, tf},
};

use crate::{
    appearance::usable_appearance,
    entry_conditions::{EntryCondition, usable_conditions},
};
use base_web::response::Failure;
use base_writing::{
    format::is_discord_id,
    sent_values::{clamped, cut_text, is_truthy, length, whole_in},
};

const WINNERS: RangeInclusive<i32> = 1..=20;
/// In minutes: a year.
const DURATION: RangeInclusive<i32> = 1..=525_600;
/// Of coins and of experience.
const REWARD: RangeInclusive<i32> = 0..=1_000_000;
const LONGEST_PRIZE: usize = 200;
const LONGEST_DESCRIPTION: usize = 2000;
const LONGEST_ITEM_ID: usize = 100;

pub(super) fn bad_request(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

/// What a draw is started with.
pub struct Asked<'a> {
    pub prize: &'a str,
    pub description: Option<&'a str>,
    pub channel_id: &'a str,
    pub winners: i32,
    pub minutes: i32,
    pub xp: i32,
    pub coins: i32,
    pub item_id: Option<&'a str>,
    /// The winners wait for the staff to accept them.
    pub needs_staff: bool,
    pub ignores_bonuses: bool,
    /// Whether an event on Discord leads to the draw.
    pub plans_event: bool,
    /// `None` when none were asked for: the draw takes those of the server.
    pub conditions: Option<Vec<EntryCondition<'a>>>,
    /// Those that come on top, whichever the others are.
    pub more_conditions: Vec<EntryCondition<'a>>,
    /// The colours and texts the draw changes for itself.
    pub look: Map<String, Value>,
}

impl<'a> Asked<'a> {
    /// What the form holds, or why it can't be read.
    pub(super) fn read(sent: &'a Value) -> Result<Self, Failure> {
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

        // What isn't a whole number becomes 0, which no draw takes.
        let whole = |name: &str| whole_in(&sent[name], &(0..=i32::MAX)).unwrap_or(0);
        let reward = |name: &str| {
            let sent = sent.get(name).filter(|sent| sent.is_number());
            clamped(sent, REWARD, 0)
        };
        let is_on = |name: &str| sent.get(name).and_then(Value::as_bool) == Some(true);
        let look = sent.get("styleOverrides").map(usable_appearance);
        Ok(Self {
            prize,
            description: sent.get("description").and_then(Value::as_str),
            channel_id,
            winners: whole("winnerCount"),
            minutes: whole("durationMinutes"),
            xp: reward("rpgXp"),
            coins: reward("rpgCoins"),
            item_id: sent.get("rpgItemId").and_then(Value::as_str),
            needs_staff: is_on("needValidation"),
            ignores_bonuses: is_on("ignoreBonuses"),
            plans_event: is_on("createDiscordEvent"),
            conditions,
            more_conditions: Vec::new(),
            look: look.unwrap_or_default(),
        })
    }

    /// The same within the limits of a draw, or why it can't start, in the language of
    /// the server.
    pub(super) fn checked(mut self, lang: Lang) -> Result<Self, Failure> {
        let wrong = |key: &str| Err(bad_request(&lang.get(key)));
        self.prize = self.prize.trim();
        if self.prize.is_empty() || length(self.prize) > LONGEST_PRIZE {
            return wrong("bot.gvw_err_prize");
        }
        if !WINNERS.contains(&self.winners) {
            return wrong("bot.gvw_err_winner_count");
        }
        if !DURATION.contains(&self.minutes) {
            return wrong("bot.gvw_err_duration");
        }
        let filled = |text: &&str| !text.is_empty();
        self.description = self.description.map(str::trim).filter(filled);
        if length(self.description.unwrap_or_default()) > LONGEST_DESCRIPTION {
            return wrong("bot.gvw_err_description");
        }
        let item_id = self.item_id.map(|id| cut_text(id.trim(), LONGEST_ITEM_ID));
        self.item_id = item_id.filter(filled);
        for reward in [&mut self.xp, &mut self.coins] {
            *reward = Ord::clamp(*reward, *REWARD.start(), *REWARD.end());
        }
        Ok(self)
    }
}
