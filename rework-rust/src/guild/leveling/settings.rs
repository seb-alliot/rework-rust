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
use guild_core::{access::Own, network::data_server};

/// The size of the pictures, in pixels.
const PICTURE: u16 = 256;

/// The settings the bot gives a server that never opened its levels. It writes
/// them down on the first message: reading them doesn't.
fn usual_settings(guild_id: &str) -> Value {
    json!({
        "guildId": guild_id,
        "enabled": false,
        "xpMin": 15,
        "xpMax": 25,
        "cooldownSeconds": 60,
        "vocalXpPerMin": 5,
        "levelUpChannelId": null,
        // Empty: the usual message is written in the language of the server.
        "levelUpMessage": "",
        "stackRewards": false,
        "ignoredChannels": [],
        "ignoredRoles": [],
        "xpMultipliers": {},
        "lengthBonusEnabled": false,
        "lengthBonusThreshold": 200,
        "lengthBonusMaxMultiplier": 2.0,
        "curveBaseXp": 100,
        "curveLinearXp": 200,
        "curveExponent": 2.0,
        "maxLevel": 0,
        "voiceRequireUnmuted": true,
        "voiceRequireUndeafened": true,
        "voiceIgnoreAfkChannel": true,
        "voiceMinMembers": 1,
        "dailyXpCap": 0,
    })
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
    let data_id = data_server(db, guild_id).await;

    // The settings and the roles belong to the server itself, the levels to
    // its network.
    type Barred = (
        Option<Vec<String>>,
        Option<Vec<String>>,
        Option<Vec<String>>,
    );
    type Totals = (i64, Option<i64>, Option<i64>, Option<i32>);
    let barred = guild::Entity::find_by_id(guild_id)
        .select_only()
        .columns([
            guild::Column::ProgressionBlacklistUserIds,
            guild::Column::ProgressionBlacklistRoleIds,
            guild::Column::ProgressionBlacklistChannelIds,
        ])
        .into_tuple::<Barred>()
        .one(db);
    let totals = level::Entity::find()
        .select_only()
        .column_as(level::Column::Id.count(), "members")
        .column_as(level::Column::Xp.sum(), "xp")
        .column_as(level::Column::Level.sum(), "levels")
        .column_as(level::Column::Level.max(), "highest")
        .filter(level::Column::GuildId.eq(data_id))
        .into_tuple::<Totals>()
        .one(db);
    let (config, rewards, barred, totals) = tokio::try_join!(
        config::Entity::find_by_id(guild_id).one(db),
        reward::Entity::find()
            .filter(reward::Column::GuildId.eq(guild_id))
            .order_by_asc(reward::Column::Level)
            .all(db),
        barred,
        totals,
    )?;

    let (users, roles, channels) = barred.unwrap_or_default();
    let users = users.unwrap_or_default();
    let (members, total_xp, levels, highest) = totals.unwrap_or_default();
    let average = if members > 0 {
        (levels.unwrap_or(0) as f64 / members as f64 + 0.5).floor() as i64
    } else {
        0
    };
    let user_ids: Vec<&str> = users.iter().map(String::as_str).collect();
    let names: HashMap<String, String> = identities::of_members(db, guild_id, &user_ids, PICTURE)
        .await?
        .into_iter()
        .map(|(user_id, who)| (user_id, who.name))
        .collect();
    let settings = config
        .as_ref()
        .map_or_else(|| usual_settings(guild_id), whole_row);
    Ok(Json(SettingsAnswer {
        config: ShownSettings {
            settings,
            progression_blacklist_user_ids: users,
            progression_blacklist_role_ids: roles.unwrap_or_default(),
            progression_blacklist_channel_ids: channels.unwrap_or_default(),
        },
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
