//! `GET /clans`: the settings in force, the clans with their members and their
//! points of the season, and what is being done to all of them.
use runique::{
    aliases::ADb,
    prelude::{serde_json::Value, *},
    translation::t,
};

use super::{
    CLANS, LEVELING,
    seasons::SeasonState,
    settings::{ServerClans, ShownSettings, settings_as_json},
};
use base_database::{server_part::ServerPart, whole_row::whole_row};
use base_redis::role_sizes;
use base_web::response::Failure;
use entities_community_life::{clan, clan_member_contribution as contribution};
use entities_servers::guild;
use guild_core::{
    access::Own,
    features::sections::{self, Sections},
    network::data_server,
    server_tasks::{self, Progress},
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownClan {
    #[serde(flatten)]
    clan: Value,
    member_count: i64,
    total_xp: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Overview<'a> {
    #[serde(flatten)]
    settings: ShownSettings<'a>,
    current_clan_season: i32,
    /// Several identifiers, with a comma between, when clans tied.
    last_winning_clan_id: Option<&'a str>,
    clans: Vec<ShownClan>,
    task_in_progress: Option<Progress>,
}

/// The points of each clan in the season, those given to the whole clan too.
pub async fn points_of_clans<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    season: i32,
) -> Result<HashMap<String, i64>, DbErr> {
    let sums: Vec<(String, Option<i64>)> =
        search!(contribution::Entity => GuildId eq data_id, Season eq season)
            .into_select()
            .select_only()
            .column(contribution::Column::ClanId)
            .column_as(contribution::Column::Xp.sum(), "points")
            .group_by(contribution::Column::ClanId)
            .into_tuple()
            .all(db)
            .await?;
    let sums = sums.into_iter();
    Ok(sums
        .map(|(clan_id, points)| (clan_id, points.unwrap_or(0)))
        .collect())
}

/// How many members have each role. Discord silent, the page is shown without.
async fn role_sizes(engine: &AEngine, guild_id: &str) -> HashMap<String, i64> {
    role_sizes::of_server(engine, guild_id)
        .await
        .unwrap_or_else(|error| {
            tracing::warn!(%error, guild_id, "effectifs des clans illisibles");
            HashMap::new()
        })
}

/// The clans, by name.
pub async fn clans_of(db: &ADb, data_id: &str) -> Result<Vec<clan::Model>, DbErr> {
    search!(clan::Entity => GuildId eq data_id, asc Name)
        .all(db)
        .await
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let sections = Sections::of(db, &member, CLANS).await?;
    let may_read = member.access.can_manage_settings()
        || sections.rights(CLANS).can_view
        || sections.rights(LEVELING).can_view;
    if !may_read {
        return Err(sections::closed(CLANS));
    }
    // Two reads of the same row: one shape for the settings, which their page
    // saves, one for the season.
    let settings = guild::Entity::find_by_id(guild_id).into_partial_model::<ServerClans>();
    let (settings, state) =
        tokio::try_join!(settings.one(db), SeasonState::of_server(db, guild_id))?;
    let (Some(settings), Some(state)) = (settings, state) else {
        let why = t("api.server_not_in_database");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };

    let data_id = data_server(db, guild_id).await;
    let (clans, points, sizes, task_in_progress) = tokio::join!(
        clans_of(db, &data_id),
        points_of_clans(db, &data_id, state.current_clan_season),
        role_sizes(&engine, guild_id),
        server_tasks::progress(&engine, CLANS, guild_id),
    );
    let points = points?;
    let clans = clans?;
    let clans = clans.iter().map(|clan| ShownClan {
        clan: whole_row(clan),
        member_count: sizes.get(&clan.role_id).copied().unwrap_or(0),
        total_xp: points.get(&clan.id).copied().unwrap_or(0),
    });
    let clans = clans.collect();
    Ok(Json(Overview {
        settings: settings_as_json(&settings),
        current_clan_season: state.current_clan_season,
        last_winning_clan_id: state.last_winning_clan_id.as_deref(),
        clans,
        task_in_progress,
    })
    .into_response())
}
