//! `GET /analytics/servers/{server_id}`: the sheet of a server whose tag is
//! worn here. Who it is, who wears its tag, its emojis used here.
use runique::chrono::TimeDelta;
use runique::sea_orm::{Condition, DerivePartialModel};
use runique::{prelude::*, translation::t};
use sea_query::{Asterisk, Func};

use super::{
    assets_used::{Assets, assets_used},
    check_is_worn,
    described::{badge_address, described},
    public_profile::{ShownProfile, profile_of},
};
use crate::{Asked, discord_server, enter_to_read, kept_if, kept_or_read, rounded, share};
use base_database::db::now;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_servers::member_profile as profile;
use guild_core::{access::InGuild, network::data_server};

const KEPT_SECONDS: u64 = 120;
const HOLDERS_SHOWN: u64 = 100;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSheet {
    pub server: ShownServer,
    pub tag_holders: Holders,
    pub assets: Assets,
    pub profile: ShownProfile,
    pub activity: Activity,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownServer {
    pub guild_id: String,
    pub name: Option<String>,
    pub icon_url: Option<String>,
    pub banner_url: Option<String>,
    pub description: Option<String>,
    pub member_count: Option<i64>,
    pub online_count: Option<i64>,
    pub tag: Option<String>,
    pub badge_url: Option<String>,
    pub is_own_guild: bool,
    pub bot_present: bool,
    pub source: String,
}

#[derive(Serialize)]
pub struct Holders {
    pub count: i64,
    pub members: Vec<Holder>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Holder {
    pub user_id: String,
    pub name: String,
    pub username: Option<String>,
    pub avatar_url: Option<String>,
    pub tag: String,
    pub badge_url: Option<String>,
    pub updated_at: Option<String>,
}

/// What those who wear the tag do here.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub messages: i64,
    pub voice_hours: f64,
    pub active7d: i64,
    /// Their share of the members, `null` when Discord doesn't tell how many.
    pub share_of_guild: Option<f64>,
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "profile::Entity")]
struct Row {
    user_id: String,
    display_name: Option<String>,
    global_name: Option<String>,
    username: Option<String>,
    avatar_url: Option<String>,
    primary_guild_tag: Option<String>,
    primary_guild_badge: Option<String>,
    primary_guild_updated_at: Option<NaiveDateTime>,
}

/// `GET /analytics/servers/{server_id}`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path((_, server_id)): Path<(String, String)>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, &mut Asked::new()).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    check_is_worn(db, &data_id, &server_id).await?;
    let cache_key = format!("guild:{guild_id}:analytics:server-detail:{server_id}");
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        // First: it keeps the emojis read below.
        let known = described(db, &server_id).await?;
        let holders = || {
            search!(profile::Entity =>
                GuildId eq data_id.as_str(), PrimaryGuildId eq server_id.as_str(),
                GuildLeftAt isnull, IsBot eq false)
            .into_select()
        };
        let rows = holders()
            .order_by_desc(profile::Column::MessageCount)
            .limit(HOLDERS_SHOWN)
            .into_partial_model::<Row>()
            .all(db);
        let lately = profile::Column::LastMessageAt.gte(now() - TimeDelta::days(7));
        let sums = holders()
            .select_only()
            .expr_as(Func::count(Expr::col(Asterisk)), "holders")
            .column_as(profile::Column::MessageCount.sum(), "messages")
            .column_as(profile::Column::VoiceTimeSeconds.sum(), "voice")
            .expr_as(
                Func::count(Expr::col(Asterisk)).filter(Condition::all().add(lately)),
                "lately",
            )
            .into_tuple::<(i64, Option<i64>, Option<i64>, i64)>()
            .one(db);
        let (rows, sums, assets, (profile, told)) = tokio::try_join!(
            rows,
            sums,
            assets_used(db, guild_id, &server_id),
            profile_of(db, &server_id, known.name.as_deref(), known.bot_present),
        )?;
        let (count, messages, voice_seconds, lately) = sums.unwrap_or_default();
        let (server, answered) = discord_server(guild_id).await;
        let size = (*server).as_ref().and_then(|server| server.member_count);

        let first = rows.first();
        let tag = known.tag.clone();
        let tag = tag.or_else(|| first?.primary_guild_tag.clone());
        let badge_url = known.badge_url(&server_id);
        let badge_url =
            badge_url.or_else(|| badge_address(&server_id, first?.primary_guild_badge.as_deref()));
        let members = rows
            .into_iter()
            .map(|row| {
                let name = row.display_name.or(row.global_name);
                let name = name.or_else(|| row.username.clone());
                let badge = badge_address(&server_id, row.primary_guild_badge.as_deref());
                Holder {
                    name: name.unwrap_or_else(|| t("api.unnamed_user").replace("{}", &row.user_id)),
                    username: row.username,
                    avatar_url: row.avatar_url,
                    tag: row
                        .primary_guild_tag
                        .or_else(|| tag.clone())
                        .unwrap_or_default(),
                    badge_url: badge.or_else(|| badge_url.clone()),
                    updated_at: row.primary_guild_updated_at.as_ref().map(iso_date),
                    user_id: row.user_id,
                }
            })
            .collect();
        let shown = ShownSheet {
            server: ShownServer {
                icon_url: known.icon_url(&server_id),
                name: known.name,
                banner_url: known.banner_url,
                description: known.description,
                member_count: known.member_count,
                online_count: known.online_count,
                tag,
                badge_url,
                is_own_guild: server_id == guild_id,
                bot_present: known.bot_present,
                source: known.source,
                guild_id: server_id.clone(),
            },
            tag_holders: Holders { count, members },
            assets,
            profile,
            activity: Activity {
                messages: messages.unwrap_or(0),
                voice_hours: rounded(voice_seconds.unwrap_or(0) as f64 / 360.0) / 10.0,
                active7d: lately,
                share_of_guild: size.and_then(|size| share(count, size)),
            },
        };
        kept_if(&shown, answered && told)
    })
    .await
}
