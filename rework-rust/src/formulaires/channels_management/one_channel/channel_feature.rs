//! `POST …/channels-management/by-channel/{channel_id}/feature`: what the bot does
//! in a channel, turned on or off. By hand: a feature is a column, picked by name.
use runique::{prelude::*, translation::t};

use entities_servers::guild::Column;

/// Those a single channel has, their name in the journal and their column.
pub const OF_ONE_CHANNEL: [(&str, &str, Column); 10] = [
    ("honeypot", "Salon piège", Column::HoneypotChannelId),
    ("funCounting", "Comptage", Column::FunCountingChannelId),
    (
        "funOneWordStory",
        "Histoire à un mot",
        Column::FunOneWordStoryChannelId,
    ),
    (
        "funGuessNumber",
        "Devine le nombre",
        Column::FunGuessNumberChannelId,
    ),
    (
        "funWordChain",
        "Chaîne de mots",
        Column::FunWordChainChannelId,
    ),
    (
        "funEmojiRiddle",
        "Rébus emoji",
        Column::FunEmojiRiddleChannelId,
    ),
    ("funNeverSay", "Ni oui ni non", Column::FunNeverSayChannelId),
    (
        "funEmojiOnly",
        "Emoji uniquement",
        Column::FunEmojiOnlyChannelId,
    ),
    (
        "funImageOfDay",
        "Image du jour",
        Column::FunImageOfDayChannelId,
    ),
    (
        "funConfession",
        "Confessions",
        Column::FunConfessionChannelId,
    ),
];
pub const AUTO_THREAD: (&str, &str) = ("autoThread", "Fils automatiques");
pub const UNLOGGED: (&str, &str) = ("logIgnored", "Exclu des logs");

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ChannelFeature {
    pub form: Forms,
}

impl ChannelFeature {
    pub const NAME: &'static str = "channel_feature";

    pub fn is_on(&self) -> bool {
        self.cleaned("enabled").unwrap_or_default()
    }

    /// The key of the feature sent.
    pub fn feature(&self) -> String {
        self.cleaned("feature").unwrap_or_default()
    }
}

impl FormAccess for ChannelFeature {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        let mut feature = ChoiceField::new("feature")
            .add_choice(AUTO_THREAD.0, "")
            .add_choice(UNLOGGED.0, "");
        for (key, ..) in OF_ONE_CHANNEL {
            feature = feature.add_choice(key, "");
        }
        form.field(&feature);
        if let Some(feature) = form.field_mut("feature") {
            let why = t("dashboard.api_err_tv_feature_unknown");
            feature.set_required(true, Some(&why));
        }
        form.field(&BooleanField::new("enabled").checked_value("on"));
    }
}

#[async_trait]
impl RuniqueForm for ChannelFeature {}
