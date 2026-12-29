//! `GET /api/dashboard/guilds/{guild_id}/channels-management/by-channel`: each
//! channel of the server with what the bot does in it.
//!
//! The dashboard turns them on or off with `forms_channels_management::ChannelFeature`.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::sea_orm::DerivePartialModel;
use runique::{prelude::*, translation::t};
use std::borrow::Cow;

use crate::threads::auto_threads::{Doing, enter};
use base_discord::{
    rights::bot_rights,
    server_content::server::{self, Channel, kind},
};
use base_web::response::Failure;
use base_writing::name_order::place_of;
use entities_channels::sticky_message as sticky;
use entities_servers::guild;
use guild_core::access::Own;

/// The channels each feature was given.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Given {
    auto_thread_channels: Option<Vec<String>>,
    log_ignored_channel_ids: Option<Vec<String>>,
    honeypot_channel_id: Option<String>,
    fun_counting_channel_id: Option<String>,
    fun_one_word_story_channel_id: Option<String>,
    fun_guess_number_channel_id: Option<String>,
    fun_word_chain_channel_id: Option<String>,
    fun_emoji_riddle_channel_id: Option<String>,
    fun_never_say_channel_id: Option<String>,
    fun_emoji_only_channel_id: Option<String>,
    fun_image_of_day_channel_id: Option<String>,
    fun_confession_channel_id: Option<String>,
    temp_voice_channel_id: Option<String>,
    temp_voice_generators: Option<Value>,
}

/// A feature of the page: its key, the text that names it, and the channels it was given.
type Feature<'a> = (&'static str, &'static str, Vec<&'a str>);

impl Given {
    /// In the order the page lists them.
    fn features(&self) -> [Feature<'_>; 12] {
        fn many(ids: &Option<Vec<String>>) -> Vec<&str> {
            ids.iter().flatten().map(String::as_str).collect()
        }
        fn one(id: &Option<String>) -> Vec<&str> {
            id.as_deref().into_iter().collect()
        }
        [
            (
                "autoThread",
                "dashboard.at_title",
                many(&self.auto_thread_channels),
            ),
            (
                "logIgnored",
                "dashboard.cm_bc_feature_log_ignored",
                many(&self.log_ignored_channel_ids),
            ),
            (
                "honeypot",
                "dashboard.cm_tab_honeypot",
                one(&self.honeypot_channel_id),
            ),
            (
                "funCounting",
                "dashboard.cm_bc_feature_counting",
                one(&self.fun_counting_channel_id),
            ),
            (
                "funOneWordStory",
                "dashboard.cm_bc_feature_one_word",
                one(&self.fun_one_word_story_channel_id),
            ),
            (
                "funGuessNumber",
                "dashboard.eco_gambling_guess",
                one(&self.fun_guess_number_channel_id),
            ),
            (
                "funWordChain",
                "dashboard.fun_wordchain_title",
                one(&self.fun_word_chain_channel_id),
            ),
            (
                "funEmojiRiddle",
                "dashboard.fun_emojiriddle_title",
                one(&self.fun_emoji_riddle_channel_id),
            ),
            (
                "funNeverSay",
                "dashboard.cm_bc_feature_never_say",
                one(&self.fun_never_say_channel_id),
            ),
            (
                "funEmojiOnly",
                "dashboard.fun_emojionly_title",
                one(&self.fun_emoji_only_channel_id),
            ),
            (
                "funImageOfDay",
                "dashboard.fun_imageofday_title",
                one(&self.fun_image_of_day_channel_id),
            ),
            (
                "funConfession",
                "dashboard.fun_tab_confessions",
                one(&self.fun_confession_channel_id),
            ),
        ]
    }

    /// The channels that open a temporary voice channel, with the first one,
    /// which has its own field.
    fn generators(&self) -> Vec<&str> {
        let added = self
            .temp_voice_generators
            .as_ref()
            .and_then(Value::as_array);
        let added = added
            .into_iter()
            .flatten()
            .filter_map(|generator| generator.get("channelId")?.as_str());
        added.chain(self.temp_voice_channel_id.as_deref()).collect()
    }
}

fn kind_name(channel: &Channel) -> &'static str {
    match channel.kind {
        kind::VOICE | kind::STAGE => "voice",
        kind::FORUM => "forum",
        _ => "text",
    }
}

#[derive(Serialize)]
pub struct ByChannelAnswer<'a> {
    pub channels: Vec<ListedChannel<'a>>,
    /// Their names, by key.
    pub features: HashMap<&'static str, Cow<'static, str>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedChannel<'a> {
    pub id: &'a str,
    pub name: &'a str,
    #[serde(rename = "type")]
    pub kind: &'a str,
    pub category_id: Option<&'a str>,
    pub category_name: Option<&'a str>,
    pub position: i64,
    pub manageable: bool,
    pub features: Vec<&'a str>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let guild_id = member.guild_id.as_str();
    let server = server::server(guild_id).await?;
    let Some(server) = (*server).as_ref() else {
        let why = json!({
            "error": t("api.discord_server_not_found"),
            "code": "tv_guild_not_found",
        });
        return Err(Failure::Refused(StatusCode::NOT_FOUND, why));
    };

    let given = guild::Entity::find_by_id(guild_id)
        .into_partial_model::<Given>()
        .one(db);
    let stickies = search!(sticky::Entity => GuildId eq guild_id)
        .into_select()
        .select_only()
        .column(sticky::Column::ChannelId)
        .into_tuple::<String>()
        .all(db);
    let (bot, read) = tokio::join!(bot_rights::on_server(guild_id), async {
        tokio::try_join!(given, stickies)
    });
    let (given, stickies) = read?;
    // The gate already refused a server the database doesn't know.
    let Some(given) = given else {
        let why = t("api.guild_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };

    let features = given.features();
    let generators = given.generators();
    let in_use = |id: &str| {
        let mut active: Vec<&str> = features
            .iter()
            .filter(|(.., channels)| channels.contains(&id))
            .map(|(key, ..)| *key)
            .collect();
        if stickies.iter().any(|channel| channel == id) {
            active.push("sticky");
        }
        if generators.contains(&id) {
            active.push("tempVoiceGenerator");
        }
        active
    };

    let category_of = |channel: &Channel| {
        let category = channel.parent_id().and_then(|id| server.channel(id));
        category.map(|category| category.name.as_str())
    };
    let mut channels: Vec<&Channel> = server
        .channels
        .iter()
        .filter(|channel| channel.kind != kind::CATEGORY && !channel.is_thread())
        .collect();
    channels.sort_by_cached_key(|channel| {
        let category = category_of(channel).unwrap_or_default();
        (place_of(category), channel.position)
    });
    let channels: Vec<_> = channels
        .into_iter()
        .map(|channel| ListedChannel {
            id: &channel.id,
            name: &channel.name,
            kind: kind_name(channel),
            category_id: channel.parent_id(),
            category_name: category_of(channel),
            position: channel.position,
            manageable: bot.as_ref().is_some_and(|bot| bot.manages(server, channel)),
            features: in_use(&channel.id),
        })
        .collect();
    let labels = features.iter().map(|(key, name, _)| (*key, t(name)));
    Ok(Json(ByChannelAnswer {
        channels,
        features: labels.collect(),
    })
    .into_response())
}
