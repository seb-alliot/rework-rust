//! `/config`: what is set on the server, at a glance
//! (`apps/bot/src/panels/generalConfigPanel.ts`). It only shows: nothing answered the
//! buttons of the bot any more.
use runique::{prelude::*, sea_orm::DerivePartialModel};

use base_database::server_part::ServerPart;
use base_discord::requests::messages::{Embed, Message};
use base_writing::sent_values::Filled;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::{embeds, panels::PRIMARY},
    sending::calls::CommandCall,
};
use entities_channels::feed;
use entities_servers::guild::{self, DigestFrequency};

#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Settings {
    public_channel_id: Option<String>,
    digest_enabled: bool,
    digest_channel_id: Option<String>,
    digest_frequency: DigestFrequency,
    moderator_role_id: Option<String>,
    github_releases_enabled: bool,
    github_releases_channel_id: Option<String>,
    github_repositories: Option<Vec<String>>,
    status_check_channel_id: Option<String>,
    log_channel_id: Option<String>,
    youtube_enabled: bool,
    youtube_channel_id: Option<String>,
    /// The channel of the videos before `youtube_channel_id`.
    nathan_channel_id: Option<String>,
}

pub async fn show(call: &CommandCall) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    let guild_id = call.guild_id.as_deref().unwrap_or_default();
    let db = &call.engine.db;
    let feeds = search!(feed::Entity => GuildId eq guild_id)
        .into_select()
        .select_only()
        .column(feed::Column::Enabled)
        .into_tuple::<bool>()
        .all(db);
    let (settings, feeds) = tokio::try_join!(Settings::of_server(db, guild_id), feeds)?;
    let embed = if let Some(settings) = settings {
        let shown = Shown { call, settings };
        shown.drawn(&feeds)
    } else {
        let title = said(call.lang, "x2_gcp_error_title");
        let details = said(call.lang, "x2_gcp_guild_missing");
        embeds::failure(call.lang, &title, details).await
    };
    call.edit_answer(&Message::embed(embed)).await
}

struct Shown<'a> {
    call: &'a CommandCall,
    settings: Settings,
}

impl Shown<'_> {
    fn drawn(&self, feeds: &[bool]) -> Embed {
        let field = |name: &str, value: String| {
            let title = self.said(&format!("main_{name}_name"));
            (title, value, true)
        };
        Embed {
            title: self.said("main_title"),
            description: Some(self.said("main_desc")),
            color: PRIMARY,
            fields: vec![
                field("news", self.news(feeds)),
                field("auto", self.automations()),
                field("channels", self.channels()),
                field("github", self.github()),
                field("staff", self.staff()),
            ],
            footer: Some(self.said("main_footer")),
            ..Embed::default()
        }
    }

    fn said(&self, name: &str) -> String {
        said(self.call.lang, &format!("x2_gcp_{name}"))
    }

    fn said_with(&self, name: &str, values: &[(&str, &str)]) -> String {
        said_with(self.call.lang, &format!("x2_gcp_{name}"), values)
    }

    fn news(&self, feeds: &[bool]) -> String {
        let active = feeds.iter().filter(|is_enabled| **is_enabled).count();
        let values = [
            ("active", &*active.to_string()),
            ("total", &feeds.len().to_string()),
            ("youtube", &self.state(self.settings.youtube_enabled)),
            ("digest", &self.state(self.settings.digest_enabled)),
        ];
        self.said_with("main_news_value", &values)
    }

    fn automations(&self) -> String {
        let github = self.state(self.settings.github_releases_enabled);
        let logs = self.channel([&self.settings.log_channel_id], "not_configured_plain");
        let values = [("github", github.as_str()), ("logs", &logs)];
        self.said_with("main_auto_value", &values)
    }

    fn channels(&self) -> String {
        let set = &self.settings;
        let digest = [&set.digest_channel_id, &set.public_channel_id];
        let youtube = [&set.youtube_channel_id, &set.nathan_channel_id];
        let values = [
            ("public", &*self.channel([&set.public_channel_id], "none")),
            ("digest", &self.channel(digest, "none")),
            ("youtube", &self.channel(youtube, "none")),
            (
                "logs",
                &self.channel([&set.log_channel_id], "not_configured_plain"),
            ),
            (
                "status",
                &self.channel([&set.status_check_channel_id], "no_restriction"),
            ),
        ];
        self.said_with("main_channels_value", &values)
    }

    fn github(&self) -> String {
        let set = &self.settings;
        if !set.github_releases_enabled {
            return self.said("disabled_plain");
        }
        let count = set.github_repositories.as_ref().map_or(0, Vec::len);
        let channel = self.channel([&set.github_releases_channel_id], "not_configured_plain");
        let values = [
            ("count", &*count.to_string()),
            ("plural", if count > 1 { "s" } else { "" }),
            ("channel", &channel),
        ];
        self.said_with("main_github_value", &values)
    }

    fn staff(&self) -> String {
        let role = self.settings.moderator_role_id.filled();
        let role = role.map_or_else(|| self.said("none"), |id| format!("<@&{id}>"));
        let frequency = self.said(match self.settings.digest_frequency {
            DigestFrequency::Daily => "digest_daily",
            DigestFrequency::Weekly => "digest_weekly",
        });
        let values = [("role", role.as_str()), ("frequency", &frequency)];
        self.said_with("main_staff_value", &values)
    }

    fn state(&self, is_on: bool) -> String {
        self.said(if is_on { "toggle_on" } else { "toggle_off" })
    }

    /// The first channel chosen among `ids`, else the text `none`.
    fn channel<const N: usize>(&self, ids: [&Option<String>; N], none: &str) -> String {
        let chosen = ids.into_iter().find_map(Filled::filled);
        chosen.map_or_else(|| self.said(none), |id| format!("<#{id}>"))
    }
}
