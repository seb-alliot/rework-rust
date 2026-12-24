//! `POST /dashboard/{guild_id}/starboard/rules`: what gets on the starboard, from how
//! many votes and where it goes. The bot writes it (`PATCH /starboard`), holds the
//! limits and puts the messages already there right.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use form_shared::{
    role_tier_lines::{add_tier_lines, tiers_sent},
    settings_parts::{
        field_text, id_sent, ids_sent, numbers_sent, several_ids, toggle, toggles_sent,
    },
};

const CHANNEL: &str = "channelId";
const COLOR: &str = "embedColor";
const NUMBERS: [&str; 4] = ["threshold", "maxMessageAgeDays", "rewardXp", "rewardCoins"];
const TOGGLES: [&str; 6] = [
    "countEmbedReactions",
    "ignoreAuthorVotes",
    "removeBelowThreshold",
    "allowBots",
    "notifyAuthor",
    "autoReactEmbed",
];
const LISTS: [&str; 6] = [
    "upvoteEmojis",
    "downvoteEmojis",
    "watchedChannels",
    "ignoredChannels",
    "autoReactChannels",
    "blockedUserIds",
];
/// The channels with a threshold of their own, and these, in the same order.
const OWN_CHANNELS: &str = "own_threshold_channel";
const OWN_THRESHOLDS: &str = "own_threshold";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct BoardSettings {
    pub form: Forms,
}

impl BoardSettings {
    pub const NAME: &'static str = "starboard";

    pub fn settings(&self) -> Map<String, Value> {
        let mut settings = numbers_sent(&self.form, &NUMBERS);
        settings.extend(toggles_sent(&self.form, &TOGGLES));
        settings.insert(CHANNEL.to_string(), id_sent(&self.form, CHANNEL));
        settings.insert(COLOR.to_string(), json!(field_text(&self.form, COLOR)));
        for name in LISTS {
            settings.insert(name.to_string(), json!(ids_sent(&self.form, name)));
        }
        settings.insert("channelThresholds".to_string(), self.own_thresholds());
        if let Some(tiers) = tiers_sent(&self.form) {
            settings.insert("tiers".to_string(), tiers);
        }
        settings
    }

    /// `null`, which the bot refuses, when one was left empty.
    fn own_thresholds(&self) -> Value {
        let channels = ids_sent(&self.form, OWN_CHANNELS);
        let thresholds = ids_sent(&self.form, OWN_THRESHOLDS);
        if channels.len() != thresholds.len() {
            return Value::Null;
        }
        let own = channels.into_iter().zip(thresholds);
        let own = own.map(|(channel, threshold)| (channel, json!(threshold.parse::<i64>().ok())));
        Value::Object(own.collect())
    }
}

impl FormAccess for BoardSettings {
    impl_form_access!();

    // Drawn by the page: its lists keep what is saved, even gone from Discord.
    fn register_fields(form: &mut Forms) {
        for name in [CHANNEL, COLOR] {
            form.field(&TextField::plaintext(name));
        }
        for name in NUMBERS {
            form.field(&NumericField::float(name));
        }
        for name in TOGGLES {
            toggle(form, name);
        }
        for name in LISTS.into_iter().chain([OWN_CHANNELS, OWN_THRESHOLDS]) {
            several_ids(form, name);
        }
        add_tier_lines(form);
    }
}

impl RuniqueForm for BoardSettings {}
