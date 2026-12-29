//! A task as it is sent: what it aims at, and the message it posts.
use runique::{
    prelude::{
        serde_json::{Map, Value},
        *,
    },
    utils::aliases::ADb,
};

use super::{
    formulaires::{
        ChannelUse, GIVEAWAY, GREATEST_MULTIPLIER, LEAST_MULTIPLIER, LONGEST_BOOST, XP_BOOST,
    },
    task,
    writes::refused,
};
use base_web::response::Failure;
use base_writing::{
    format::is_hex_color,
    sent_values::{cut_text, number, text},
};
use entities_community_life::giveaway_template;

/// Discord's own limits.
const LONGEST_MESSAGE: usize = 2000;
const LONGEST_TITLE: usize = 256;
const LONGEST_DESCRIPTION: usize = 4096;
const LONGEST_ADDRESS: usize = 500;

/// What a task aims at, by its kind.
pub struct Aim {
    pub target_id: Option<String>,
    pub template_id: Option<String>,
    pub multiplier: Option<f64>,
    pub hours: Option<i32>,
}

impl Aim {
    /// Read in `body`, or in the task as it was for what isn't sent.
    pub fn of(kind: &str, body: &Value, before: Option<&task::Model>) -> Self {
        let id = |name: &str, kept: Option<&String>| match body.get(name) {
            Some(sent) => sent.as_str().map(str::to_string),
            None => kept.cloned(),
        };
        let id = |name, kept| id(name, kept).filter(|id| !id.is_empty());
        let boost = |name: &str, kept: Option<f64>| match body.get(name) {
            Some(Value::Null) => None,
            Some(Value::String(empty)) if empty.is_empty() => None,
            Some(sent) => number(Some(sent)),
            None => kept,
        };
        let is_boost = kind == XP_BOOST;
        let multiplier = before.and_then(|task| task.xp_boost_multiplier);
        let hours = before.and_then(|task| task.xp_boost_hours).map(f64::from);
        Self {
            target_id: id("targetId", before.and_then(|task| task.target_id.as_ref())),
            template_id: id(
                "giveawayTemplateId",
                before.and_then(|task| task.giveaway_template_id.as_ref()),
            )
            .filter(|_| kind == GIVEAWAY),
            multiplier: boost("xpBoostMultiplier", multiplier)
                .filter(|_| is_boost)
                .map(|multiplier| (multiplier * 100.0).round() / 100.0),
            hours: boost("xpBoostHours", hours)
                .filter(|_| is_boost)
                .map(|hours| hours.round() as i32),
        }
    }

    fn has_boost(&self) -> bool {
        let multipliers = LEAST_MULTIPLIER..=GREATEST_MULTIPLIER;
        self.multiplier
            .is_some_and(|value| multipliers.contains(&value))
            && self
                .hours
                .is_some_and(|hours| (1..=LONGEST_BOOST).contains(&hours))
    }

    /// Refuses a task that would fail when its time comes.
    pub async fn check(&self, db: &ADb, guild_id: &str, kind: &str) -> Result<(), Failure> {
        let missing = if ChannelUse::of(kind) == ChannelUse::Required && self.target_id.is_none() {
            Some("api.scheduled_task_channel_missing")
        } else if kind == GIVEAWAY && self.template_id.is_none() {
            Some("api.scheduled_task_template_missing")
        } else if kind == XP_BOOST && !self.has_boost() {
            Some("api.scheduled_task_boost_missing")
        } else {
            None
        };
        if let Some(why) = missing {
            return Err(refused(why));
        }
        let Some(template_id) = self.template_id.as_deref() else {
            return Ok(());
        };
        let known = search!(
            giveaway_template::Entity => Id eq template_id, GuildId eq guild_id
        );
        if known.count(db).await? == 0 {
            return Err(refused("api.scheduled_task_template_unknown"));
        }
        Ok(())
    }
}

/// The text of the message, cut where Discord would refuse it when its time comes.
pub fn message_in(sent: &Value) -> Option<String> {
    let message = text(Some(sent));
    (!message.is_empty()).then(|| cut_text(message, LONGEST_MESSAGE).to_string())
}

/// The four parts of an embed the bot shows; none without any.
pub fn embed_in(sent: &Value) -> Option<Value> {
    let mut embed = Map::new();
    let mut put = |name: &str, value: &str| {
        if !value.is_empty() {
            embed.insert(name.to_string(), value.into());
        }
    };
    let written = |name: &str| text(sent.get(name));
    put("title", cut_text(written("title"), LONGEST_TITLE));
    let description = cut_text(written("description"), LONGEST_DESCRIPTION);
    put("description", description);
    let raw = |name: &str| sent[name].as_str().unwrap_or_default();
    if raw("imageUrl").starts_with("https://") {
        put("imageUrl", cut_text(raw("imageUrl"), LONGEST_ADDRESS));
    }
    if is_hex_color(raw("color")) {
        put("color", raw("color"));
    }
    (!embed.is_empty()).then_some(Value::Object(embed))
}
