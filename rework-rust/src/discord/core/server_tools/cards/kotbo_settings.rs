//! Which settings of Kotbo use a role or a channel. Rather than a list of columns to keep
//! up to date, the settings of the server are read, and every column named `…RoleId(s)` or
//! `…ChannelId(s)` that holds the identifier counts
//! (`apps/bot/src/services/moderation/kotboReferencesService.ts`).
//!
//! The identifiers kept in a JSON column aren't seen.
use runique::{
    prelude::{BoxFuture, serde_json::Value, *},
    sea_orm::{IdenStatic, Iterable},
    translation::Lang,
};

use base_database::data_server::data_server_of;
use discord_shared::{language::said, screens::lists::joined_within};
use entities_automations::auto_response;
use entities_channels::{auto_thread_config, channel_health_config, sticky_message, thread_panel};
use entities_community_life::{
    birthday_config, giveaway_config, reaction_role_menu, suggestion_config,
};
use entities_games::{archipelago_config, drop_config, economy_config, shop_offer};
use entities_measures::audit_logger_config;
use entities_progression::{
    auto_leaderboard, level_config, level_role_reward, ranked_config, ranked_tier_role,
    reputation_config, reputation_tier, starboard_config,
};
use entities_protection::{
    aegis_config, auto_mod_config, raid_protection_config, spam_detection_config,
    tag_automod_config, tag_automod_rule,
};
use entities_questionnaires::recruitment_panel;
use entities_sanctions::ban_appeal_config;
use entities_servers::{
    guild, guild_log_event_config, welcome_config, welcome_menu_page, welcome_thread_config,
};
use entities_settings::{dashboard_feature_config, dashboard_feature_role_access};
use entities_support::wellbeing_config;
use entities_team::{staff_hierarchy, staff_list_panel, staff_role, tutoring_config};
use entities_websites::site_forum_category;

use super::{Field, LONGEST_FIELD, and_more};

#[derive(Clone, Copy)]
pub enum Kind {
    Role,
    Channel,
}

impl Kind {
    /// Whether the column holds identifiers of this kind.
    fn is_in(self, column: &str) -> bool {
        let column = column.strip_suffix('s').unwrap_or(column);
        let (alone, last) = match self {
            Self::Role => ("roleId", "RoleId"),
            Self::Channel => ("channelId", "ChannelId"),
        };
        column == alone || column.ends_with(last)
    }
}

/// What is looked for, and where.
struct Asked<'a> {
    db: &'a ADb,
    guild_id: &'a str,
    kind: Kind,
    id: &'a str,
}

type Columns<'a> = BoxFuture<'a, Result<Vec<String>, DbErr>>;

/// A table of settings.
struct Source {
    /// Its text in `locales/{fr,en}/kotbo_references.json`.
    name: &'static str,
    read: for<'a> fn(&'a Asked<'a>) -> Columns<'a>,
}

impl Source {
    /// Each server has its own.
    const fn of_server<E: EntityTrait>(name: &'static str) -> Self {
        Self {
            name,
            read: |asked| Box::pin(async move { columns_with::<E>(asked, asked.guild_id).await }),
        }
    }

    /// The servers of a network share them.
    const fn of_network<E: EntityTrait>(name: &'static str) -> Self {
        Self {
            name,
            read: |asked| {
                Box::pin(async move {
                    let home = data_server_of(asked.db, asked.guild_id, E::default()).await;
                    columns_with::<E>(asked, &home).await
                })
            },
        }
    }
}

static SOURCES: [Source; 43] = [
    Source::of_server::<guild::Entity>("guild"),
    Source::of_server::<welcome_config::Entity>("welcome_config"),
    Source::of_server::<welcome_thread_config::Entity>("welcome_thread_config"),
    Source::of_server::<raid_protection_config::Entity>("raid_protection_config"),
    Source::of_server::<auto_mod_config::Entity>("auto_mod_config"),
    Source::of_server::<tag_automod_config::Entity>("tag_automod_config"),
    Source::of_server::<spam_detection_config::Entity>("spam_detection_config"),
    Source::of_server::<audit_logger_config::Entity>("audit_logger_config"),
    Source::of_server::<level_config::Entity>("level_config"),
    Source::of_network::<economy_config::Entity>("economy_config"),
    Source::of_network::<reputation_config::Entity>("reputation_config"),
    Source::of_server::<birthday_config::Entity>("birthday_config"),
    Source::of_server::<archipelago_config::Entity>("archipelago_config"),
    Source::of_server::<giveaway_config::Entity>("giveaway_config"),
    Source::of_server::<suggestion_config::Entity>("suggestion_config"),
    Source::of_server::<starboard_config::Entity>("starboard_config"),
    Source::of_server::<ban_appeal_config::Entity>("ban_appeal_config"),
    Source::of_network::<tutoring_config::Entity>("tutoring_config"),
    Source::of_server::<wellbeing_config::Entity>("wellbeing_config"),
    Source::of_server::<channel_health_config::Entity>("channel_health_config"),
    Source::of_network::<aegis_config::Entity>("aegis_config"),
    Source::of_network::<ranked_config::Entity>("ranked_config"),
    Source::of_server::<dashboard_feature_config::Entity>("dashboard_feature_config"),
    Source::of_server::<dashboard_feature_role_access::Entity>("dashboard_feature_role_access"),
    Source::of_server::<auto_thread_config::Entity>("auto_thread_config"),
    Source::of_server::<thread_panel::Entity>("thread_panel"),
    Source::of_server::<sticky_message::Entity>("sticky_message"),
    Source::of_network::<auto_response::Entity>("auto_response"),
    Source::of_server::<reaction_role_menu::Entity>("reaction_role_menu"),
    Source::of_server::<level_role_reward::Entity>("level_role_reward"),
    Source::of_network::<reputation_tier::Entity>("reputation_tier"),
    Source::of_server::<ranked_tier_role::Entity>("ranked_tier_role"),
    Source::of_network::<shop_offer::Entity>("shop_offer"),
    Source::of_network::<tag_automod_rule::Entity>("tag_automod_rule"),
    Source::of_server::<guild_log_event_config::Entity>("guild_log_event_config"),
    Source::of_network::<staff_role::Entity>("staff_role"),
    Source::of_network::<staff_hierarchy::Entity>("staff_hierarchy"),
    Source::of_server::<staff_list_panel::Entity>("staff_list_panel"),
    Source::of_server::<recruitment_panel::Entity>("recruitment_panel"),
    Source::of_server::<welcome_menu_page::Entity>("welcome_menu_page"),
    Source::of_network::<site_forum_category::Entity>("site_forum_category"),
    Source::of_server::<auto_leaderboard::Entity>("auto_leaderboard"),
    Source::of_server::<drop_config::Entity>("drop_config"),
];

/// The columns of the table that hold the identifier, in plain words, each once.
async fn columns_with<E: EntityTrait>(
    asked: &Asked<'_>,
    guild_id: &str,
) -> Result<Vec<String>, DbErr> {
    let named = |name: &str| E::Column::iter().find(|column| column.as_str() == name);
    // The table of the servers themselves has no other.
    let Some(server) = named("guildId").or_else(|| named("id")) else {
        return Ok(Vec::new());
    };
    let columns = E::Column::iter().filter(|column| asked.kind.is_in(column.as_str()));
    let columns = Vec::from_iter(columns);
    if columns.is_empty() {
        return Ok(Vec::new());
    }
    const FEATURE_NAME: &str = "featureName";
    let read = columns.iter().copied().chain(named(FEATURE_NAME));
    let rows: Vec<Value> = E::find()
        .select_only()
        .columns(read)
        .filter(server.eq(guild_id))
        .into_json()
        .all(asked.db)
        .await?;

    let mut found = Vec::new();
    for row in &rows {
        for column in &columns {
            let name = column.as_str();
            let holds_it = match row.get(name) {
                Some(Value::String(id)) => id == asked.id,
                Some(Value::Array(ids)) => ids.iter().any(|id| id == asked.id),
                _ => false,
            };
            if !holds_it {
                continue;
            }
            let field = in_words(name);
            // The name of a module says more than that of its column.
            let field = match row.get(FEATURE_NAME).and_then(Value::as_str) {
                Some(feature) => format!("{feature} · {field}"),
                None => field,
            };
            if !found.contains(&field) {
                found.push(field);
            }
        }
    }
    Ok(found)
}

/// `captchaUnverifiedRoleId` gives `captcha unverified role`.
fn in_words(column: &str) -> String {
    let column = column.strip_suffix('s').unwrap_or(column);
    let column = column.strip_suffix("Id").unwrap_or(column);
    let mut words = String::with_capacity(column.len() + 4);
    for letter in column.chars() {
        if letter.is_ascii_uppercase() && !words.is_empty() {
            words.push(' ');
        }
        words.push(letter.to_ascii_lowercase());
    }
    words
}

/// The field of a card that names the settings using the role or the channel `id`.
pub async fn settings_field(db: &ADb, lang: Lang, guild_id: &str, kind: Kind, id: &str) -> Field {
    let asked = Asked {
        db,
        guild_id,
        kind,
        id,
    };
    let mut lines = Vec::new();
    for source in &SOURCES {
        match (source.read)(&asked).await {
            Ok(columns) => {
                let name = lang.get(&format!("kotbo_references.{}", source.name));
                lines.extend(
                    columns
                        .iter()
                        .map(|column| format!("• **{name}** : {column}")),
                );
            }
            // The others still tell something.
            Err(error) => {
                tracing::warn!(%error, table = source.name, "réglages illisibles pour une fiche");
            }
        }
    }
    let value = if lines.is_empty() {
        said(lang, "fi_kotbo_refs_none")
    } else {
        joined_within(&lines, "\n", LONGEST_FIELD, |count| and_more(lang, count))
    };
    (said(lang, "fi_kotbo_refs_title"), value, false)
}
