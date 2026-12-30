//! `GET /leveling`: how members earn levels, the roles they get, how far they
//! are, and who never progresses.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{LEVELING, enter_to_read};
use base_database::whole_row::whole_row;
use base_discord_people::identities;
use base_web::response::Failure;
use entities_progression::{
    level_config as config, level_role_reward as reward, member_level as level,
};
use entities_servers::guild;
use guild_core::{access::Own, network::data_server_of};

/// The size of the pictures, in pixels.
const PICTURE: u16 = 256;

/// The settings the bot gives a server that never opened its levels. It writes
/// them down on the first message: reading them doesn't.
pub(super) fn usual_settings(guild_id: &str) -> config::Model {
    config::Model {
        guild_id: guild_id.to_string(),
        enabled: false,
        xp_min: 15,
        xp_max: 25,
        cooldown_seconds: 60,
        vocal_xp_per_min: 5,
        level_up_channel_id: None,
        // Empty: the usual message is written in the language of the server.
        level_up_message: String::new(),
        stack_rewards: false,
        ignored_channels: Some(Vec::new()),
        ignored_roles: Some(Vec::new()),
        xp_multipliers: Some(json!({})),
        length_bonus_enabled: false,
        length_bonus_threshold: 200,
        length_bonus_max_multiplier: 2.0,
        curve_base_xp: 100,
        curve_linear_xp: 200,
        curve_exponent: 2.0,
        max_level: 0,
        voice_require_unmuted: true,
        voice_require_undeafened: true,
        voice_ignore_afk_channel: true,
        voice_min_members: 1,
        daily_xp_cap: 0,
    }
}

/// The settings, with who and what never earns anything.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSettings {
    #[serde(flatten)]
    pub settings: Value,
    pub progression_blacklist_user_ids: Vec<String>,
    pub progression_blacklist_role_ids: Vec<String>,
    pub progression_blacklist_channel_ids: Vec<String>,
}

impl ShownSettings {
    pub(super) async fn of<C: ConnectionTrait>(
        db: &C,
        guild_id: &str,
        settings: Value,
    ) -> Result<Self, DbErr> {
        type Barred = (
            Option<Vec<String>>,
            Option<Vec<String>>,
            Option<Vec<String>>,
        );
        let barred = guild::Entity::find_by_id(guild_id)
            .select_only()
            .columns([
                guild::Column::ProgressionBlacklistUserIds,
                guild::Column::ProgressionBlacklistRoleIds,
                guild::Column::ProgressionBlacklistChannelIds,
            ])
            .into_tuple::<Barred>()
            .one(db)
            .await?;
        let (users, roles, channels) = barred.unwrap_or_default();
        Ok(Self {
            settings,
            progression_blacklist_user_ids: users.unwrap_or_default(),
            progression_blacklist_role_ids: roles.unwrap_or_default(),
            progression_blacklist_channel_ids: channels.unwrap_or_default(),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsAnswer {
    pub config: ShownSettings,
    pub rewards: Vec<Value>,
    pub stats: SettingsStats,
    pub blacklist_names: HashMap<String, String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsStats {
    pub member_count: i64,
    pub total_xp: i64,
    pub avg_level: i64,
    pub max_level: i32,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, LEVELING).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server_of(db, guild_id, level::Entity).await;

    // The settings and the roles belong to the server itself, the levels to
    // its network.
    type Totals = (i64, Option<i64>, Option<i64>, Option<i32>);
    let config = async {
        let saved = search!(config::Entity => GuildId eq guild_id)
            .first(db)
            .await?;
        let settings = saved.unwrap_or_else(|| usual_settings(guild_id));
        ShownSettings::of(db, guild_id, whole_row(&settings)).await
    };
    let totals = level::Entity::find()
        .select_only()
        .column_as(level::Column::Id.count(), "members")
        .column_as(level::Column::Xp.sum(), "xp")
        .column_as(level::Column::Level.sum(), "levels")
        .column_as(level::Column::Level.max(), "highest")
        .filter(level::Column::GuildId.eq(data_id))
        .into_tuple::<Totals>()
        .one(db);
    let (config, rewards, totals) = tokio::try_join!(
        config,
        search!(reward::Entity => GuildId eq guild_id, asc Level).all(db),
        totals,
    )?;

    let (members, total_xp, levels, highest) = totals.unwrap_or_default();
    let average = if members > 0 {
        (levels.unwrap_or(0) as f64 / members as f64 + 0.5).floor() as i64
    } else {
        0
    };
    let users = &config.progression_blacklist_user_ids;
    let user_ids: Vec<&str> = users.iter().map(String::as_str).collect();
    let names: HashMap<String, String> = identities::of_members(db, guild_id, &user_ids, PICTURE)
        .await?
        .into_iter()
        .map(|(user_id, who)| (user_id, who.name))
        .collect();
    Ok(Json(SettingsAnswer {
        config,
        rewards: rewards.iter().map(whole_row).collect(),
        stats: SettingsStats {
            member_count: members,
            total_xp: total_xp.unwrap_or(0),
            avg_level: average,
            max_level: highest.unwrap_or(0),
        },
        blacklist_names: names,
    })
    .into_response())
}
