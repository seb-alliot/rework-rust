//! What was sent, and where each change goes.
use runique::prelude::{serde_json::Value, *};

use super::MAX_FAVORITES;
use base::{
    common::{
        database::db::set_if_present,
        writing::format::{discord_id_in, strings_in},
    },
    discord::server_content::server::Server,
};
use entities_servers::guild;
use entities_settings::dashboard_settings;
use guild_core::features::Changes as Section;

/// A channel or a role. Not sent, it stays; sent empty, there is none anymore.
#[derive(Default, Clone)]
struct Choice(Option<Option<String>>);

impl<'de> Deserialize<'de> for Choice {
    fn deserialize<D: Deserializer<'de>>(field: D) -> Result<Self, D::Error> {
        let sent = Option::<String>::deserialize(field)?;
        Ok(Self(Some(sent.as_deref().and_then(discord_id_in))))
    }
}

impl Choice {
    /// The identifier chosen; `None` when nothing is sent or it is taken away.
    fn chosen_id(&self) -> Option<&str> {
        self.0.as_ref()?.as_deref()
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Changes {
    /// Where the alerts go.
    discord_channel: Choice,
    log_channel_id: Choice,
    log_ignored_channel_ids: Option<Vec<Value>>,
    config_channel_id: Choice,
    public_channel_id: Choice,
    news_channel_id: Choice,
    digest_channel_id: Choice,
    meeting_announcement_channel_id: Choice,
    meeting_voice_channel_id: Choice,
    sanction_alert_channel_id: Choice,
    moderator_role_id: Choice,
    base_staff_role_id: Choice,
    test_staff_role_id: Choice,

    regulation_channel_id: Choice,
    regulation_role_id: Choice,
    regulation_verification_enabled: Option<bool>,
    regulation_lock_enabled: Option<bool>,

    propagate_sanctions: Option<bool>,
    cross_server_sanctions_enabled: Option<bool>,
    sanction_report_enabled: Option<bool>,
    sanction_report_skip_bots: Option<bool>,
    analytics_enabled: Option<bool>,
    translation_enabled: Option<bool>,
    code_police_enabled: Option<bool>,
    github_releases_enabled: Option<bool>,
    digest_enabled: Option<bool>,
    auto_thread_enabled: Option<bool>,
    youtube_enabled: Option<bool>,
    twitch_enabled: Option<bool>,
    social_networks_enabled: Option<bool>,

    pub(super) message_template: Option<String>,
    pub(super) sidebar_favorites: Option<Vec<Value>>,
}

impl Changes {
    /// The channels chosen, without those taken away.
    pub(super) fn chosen_channels(&self) -> impl Iterator<Item = &str> {
        [
            &self.discord_channel,
            &self.log_channel_id,
            &self.config_channel_id,
            &self.public_channel_id,
            &self.news_channel_id,
            &self.digest_channel_id,
            &self.meeting_announcement_channel_id,
            &self.meeting_voice_channel_id,
            &self.sanction_alert_channel_id,
            &self.regulation_channel_id,
        ]
        .into_iter()
        .filter_map(Choice::chosen_id)
    }

    /// The roles chosen, without those taken away.
    pub(super) fn chosen_roles(&self) -> impl Iterator<Item = &str> {
        [
            &self.moderator_role_id,
            &self.base_staff_role_id,
            &self.test_staff_role_id,
            &self.regulation_role_id,
        ]
        .into_iter()
        .filter_map(Choice::chosen_id)
    }

    pub(super) fn are_all_on(&self, server: &Server) -> bool {
        self.chosen_channels()
            .all(|id| server.channels.iter().any(|channel| channel.id == id))
            && self
                .chosen_roles()
                .all(|id| server.roles.iter().any(|role| role.id == id))
    }

    /// The sections that show or follow these settings too.
    pub(super) fn sections(&self) -> Vec<(&'static str, Section)> {
        let switch = |enabled: Option<bool>| Section {
            enabled,
            ..Default::default()
        };
        let channel = |channel: &Choice| Section {
            channel_id: channel.0.clone(),
            ..Default::default()
        };
        vec![
            (
                "digest",
                Section {
                    enabled: self.digest_enabled,
                    ..channel(&self.digest_channel_id)
                },
            ),
            (
                "meetings",
                Section {
                    secondary_channel_id: self.meeting_voice_channel_id.0.clone(),
                    ..channel(&self.meeting_announcement_channel_id)
                },
            ),
            ("logs", channel(&self.log_channel_id)),
            ("regulation", channel(&self.regulation_channel_id)),
            ("settings", channel(&self.config_channel_id)),
            ("dashboard", channel(&self.public_channel_id)),
            ("news", channel(&self.news_channel_id)),
            ("translation", switch(self.translation_enabled)),
            ("codepolice", switch(self.code_police_enabled)),
            ("auto_thread", switch(self.auto_thread_enabled)),
            ("youtube", switch(self.youtube_enabled)),
            ("twitch", switch(self.twitch_enabled)),
            ("social_networks", switch(self.social_networks_enabled)),
        ]
    }

    /// The dashboard's own settings; nothing set when none is sent.
    pub(super) fn of_dashboard(&self) -> dashboard_settings::ActiveModel {
        let favorites = self.sidebar_favorites.clone().map(|favorites| {
            let mut known = HashSet::new();
            let favorites = Value::Array(favorites);
            strings_in(&favorites)
                .map(str::trim)
                .filter(|path| path.starts_with('/') && known.insert(*path))
                .take(MAX_FAVORITES)
                .map(str::to_string)
                .collect::<Vec<_>>()
        });
        dashboard_settings::ActiveModel {
            message_template: set_if_present(self.message_template.clone()),
            sidebar_favorites: set_if_present(favorites.map(Some)),
            ..Default::default()
        }
    }

    pub(super) fn into_guild(self) -> guild::ActiveModel {
        let ignored_channels = self.log_ignored_channel_ids.map(|channels| {
            let mut known = HashSet::new();
            let channels = Value::Array(channels);
            strings_in(&channels)
                .filter_map(discord_id_in)
                .filter(|id| known.insert(id.clone()))
                .collect::<Vec<_>>()
        });
        guild::ActiveModel {
            status_check_channel_id: set_if_present(self.discord_channel.0),
            log_channel_id: set_if_present(self.log_channel_id.0),
            log_ignored_channel_ids: set_if_present(ignored_channels.map(Some)),
            config_channel_id: set_if_present(self.config_channel_id.0),
            public_channel_id: set_if_present(self.public_channel_id.0),
            news_channel_id: set_if_present(self.news_channel_id.0),
            digest_channel_id: set_if_present(self.digest_channel_id.0),
            meeting_announcement_channel_id: set_if_present(self.meeting_announcement_channel_id.0),
            meeting_voice_channel_id: set_if_present(self.meeting_voice_channel_id.0),
            sanction_alert_channel_id: set_if_present(self.sanction_alert_channel_id.0),
            moderator_role_id: set_if_present(self.moderator_role_id.0),
            base_staff_role_id: set_if_present(self.base_staff_role_id.0),
            test_staff_role_id: set_if_present(self.test_staff_role_id.0),
            regulation_channel_id: set_if_present(self.regulation_channel_id.0),
            regulation_role_id: set_if_present(self.regulation_role_id.0),
            regulation_verification_enabled: set_if_present(self.regulation_verification_enabled),
            regulation_lock_enabled: set_if_present(self.regulation_lock_enabled),
            propagate_sanctions: set_if_present(self.propagate_sanctions),
            sanction_sync_enabled: set_if_present(self.propagate_sanctions),
            cross_server_sanctions_enabled: set_if_present(self.cross_server_sanctions_enabled),
            sanction_report_enabled: set_if_present(self.sanction_report_enabled),
            sanction_report_skip_bots: set_if_present(self.sanction_report_skip_bots),
            analytics_enabled: set_if_present(self.analytics_enabled),
            translation_enabled: set_if_present(self.translation_enabled),
            code_police_enabled: set_if_present(self.code_police_enabled),
            github_releases_enabled: set_if_present(self.github_releases_enabled),
            digest_enabled: set_if_present(self.digest_enabled),
            auto_thread_enabled: set_if_present(self.auto_thread_enabled),
            ..Default::default()
        }
    }
}
