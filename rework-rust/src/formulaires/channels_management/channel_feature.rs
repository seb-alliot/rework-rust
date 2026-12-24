//! `POST …/channels-management/by-channel/{channel_id}/feature`: what the bot does
//! in a channel, turned on or off. By hand: a feature is a column, picked by name.
use runique::{prelude::*, translation::t};

use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::db::{now, read_column},
    entities::guild::{ActiveModel, Column, Entity},
    guild::{self, channels::auto_threads},
};

/// Those a single channel has, their name in the journal and their column.
const OF_ONE_CHANNEL: [(&str, &str, Column); 10] = [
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
const AUTO_THREAD: (&str, &str) = ("autoThread", "Fils automatiques");
const UNLOGGED: (&str, &str) = ("logIgnored", "Exclu des logs");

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

    /// Turns the feature on or off in the channel, and gives its name. Turning on one
    /// that a single channel has takes it from the other.
    pub async fn turn(
        &self,
        engine: &AEngine,
        guild_id: &str,
        channel_id: &str,
    ) -> Result<&'static str, DbErr> {
        let (db, is_on) = (&engine.db, self.is_on());
        let feature = self.cleaned::<String>("feature").unwrap_or_default();
        // The server only keeps a copy of those: their rules say it.
        if feature == AUTO_THREAD.0 {
            auto_threads::turn_in_channel(engine, guild_id, channel_id, is_on).await?;
            return Ok(AUTO_THREAD.1);
        }
        let single = OF_ONE_CHANNEL.into_iter().find(|(key, ..)| *key == feature);
        let name = if let Some((_, name, column)) = single {
            let channel = is_on.then(|| channel_id.to_string());
            Entity::update_many()
                .col_expr(column, Expr::value(channel))
                .col_expr(Column::UpdatedAt, Expr::value(now()))
                .filter(Column::Id.eq(guild_id))
                .exec(db)
                .await?;
            name
        } else {
            let saved: Option<Option<Vec<String>>> =
                read_column::<Entity, _>(db, Column::LogIgnoredChannelIds, (Column::Id, guild_id))
                    .await?;
            let mut channels = saved.flatten().unwrap_or_default();
            if !is_on {
                channels.retain(|id| id != channel_id);
            } else if !channels.iter().any(|id| id == channel_id) {
                channels.push(channel_id.to_string());
            }
            let changes = ActiveModel {
                log_ignored_channel_ids: Set(Some(channels)),
                ..Default::default()
            };
            guild::save(db, guild_id, changes).await?;
            UNLOGGED.1
        };
        forget_server_at_once(engine, guild_id).await;
        Ok(name)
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
