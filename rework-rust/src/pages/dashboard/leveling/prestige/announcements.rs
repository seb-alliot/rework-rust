//! Where the bot says who changed tier, and with which words.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::answer::Overview;
use crate::pages::dashboard::shared::{
    form_choices::{Choice, keeping},
    translated_texts::{text, text_with},
};

/// The tiers a sample message names: the third and the fourth of the ladder.
const SAMPLE_FROM: usize = 2;
const SAMPLE_TIER: usize = 3;

#[derive(Serialize)]
pub struct Announcements {
    saved: Value,
    channel_id: String,
    /// With the saved one, even gone from the server.
    channels: Vec<Choice>,
    /// What the channel picked means.
    said: String,
    /// No channel holds the announcements yet.
    may_create: bool,
    says_promotions: bool,
    says_demotions: bool,
    is_in_global: bool,
    promotion: String,
    demotion: String,
    /// What replaces each variable in the previews.
    sample: Value,
}

pub fn load(overview: &Overview, channels: Option<Vec<Choice>>) -> Announcements {
    let Overview { config, ladder, .. } = overview;
    let id = config.announce_channel_id.as_deref().unwrap_or_default();
    let known = channels.as_deref().unwrap_or_default();
    let found = known.iter().find(|channel| channel.id == id);
    // An empty list is Discord not answering, not a channel that is gone.
    let is_gone = !id.is_empty() && !known.is_empty() && found.is_none();
    let is_set = !id.is_empty() && !is_gone;
    let name_at = |at: usize, usual: &str| {
        ladder
            .get(at.min(ladder.len().saturating_sub(1)))
            .map_or_else(|| usual.to_string(), |tier| tier.name.clone())
    };
    Announcements {
        saved: config.saved(),
        channel_id: id.to_string(),
        said: if is_gone {
            text("prg_announce_channel_missing")
        } else if is_set {
            let name = found.map_or(id, |channel| channel.name.trim_start_matches(['#', ' ']));
            text_with("prg_announce_channel_set", &[("channel", name)])
        } else {
            text("prg_announce_channel_desc")
        },
        may_create: !is_set,
        channels: keeping(
            channels.unwrap_or_default(),
            &[&config.announce_channel_id],
            "#",
        ),
        says_promotions: config.announce_promotions,
        says_demotions: config.announce_demotions,
        is_in_global: config.global_leaderboard,
        promotion: config
            .announce_promotion_message
            .clone()
            .unwrap_or_default(),
        demotion: config.announce_demotion_message.clone().unwrap_or_default(),
        sample: json!({
            "user": format!("@{}", text("mb_member_fallback")),
            "tier": name_at(SAMPLE_TIER, "Gold I"),
            "from": name_at(SAMPLE_FROM, "Silver III"),
            "rp": "2 000",
        }),
    }
}
