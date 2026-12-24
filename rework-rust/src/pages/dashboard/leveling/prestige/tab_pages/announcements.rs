//! Where the bot says who changed tier, and with which words.
use runique::prelude::serde_json::{Value, json};
use runique::{http::request::Request as Page, prelude::*};

use crate::answer::Overview;
use guild_prestige::formulaires::RankingSettings;
use pages_core::dashboard::shared::{
    forms::form_choices::{Choice, with_missing_choices},
    writing::translated_texts::{text, text_with},
};

/// The tiers a sample message names: the third and the fourth of the ladder.
const SAMPLE_FROM: usize = 2;
const SAMPLE_TIER: usize = 3;

#[derive(Serialize)]
pub struct Announcements {
    place: Place,
    messages: RankingSettings,
    /// What replaces each variable in the previews.
    sample: Value,
}

/// What is saved as soon as it is picked.
#[derive(Serialize)]
pub struct Place {
    form: RankingSettings,
    channel_id: String,
    /// With the saved one, even gone from the server.
    channels: Vec<Choice>,
    /// What the channel picked means.
    said: String,
    /// No channel holds the announcements yet.
    may_create: bool,
}

/// `sent`: the messages that were refused.
pub fn load(
    overview: &Overview,
    channels: Option<Vec<Choice>>,
    request: &Page,
    sent: Option<RankingSettings>,
) -> Announcements {
    let Overview { config, ladder, .. } = overview;
    let name_at = |at: usize, usual: &str| {
        ladder
            .get(at.min(ladder.len().saturating_sub(1)))
            .map_or_else(|| usual.to_string(), |tier| tier.name.clone())
    };
    Announcements {
        place: load_place(overview, channels, request),
        messages: sent.unwrap_or_else(|| config.form(request, &RankingSettings::MESSAGES)),
        sample: json!({
            "user": format!("@{}", text("mb_member_fallback")),
            "tier": name_at(SAMPLE_TIER, "Gold I"),
            "from": name_at(SAMPLE_FROM, "Silver III"),
            "rp": "2 000",
        }),
    }
}

pub fn load_place(overview: &Overview, channels: Option<Vec<Choice>>, request: &Page) -> Place {
    let config = &overview.config;
    let id = config.announce_channel_id.as_deref().unwrap_or_default();
    let known = channels.as_deref().unwrap_or_default();
    let found = known.iter().find(|channel| channel.id == id);
    // An empty list is Discord not answering, not a channel that is gone.
    let is_gone = !id.is_empty() && !known.is_empty() && found.is_none();
    let is_set = !id.is_empty() && !is_gone;
    Place {
        form: config.form(request, &RankingSettings::PLACE),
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
        channels: with_missing_choices(
            channels.unwrap_or_default(),
            &[&config.announce_channel_id],
            "#",
        ),
    }
}
