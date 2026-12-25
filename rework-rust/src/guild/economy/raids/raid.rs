//! `GET /economy/raid`: the bosses the whole server fights, the raid under way
//! or how the last one went, and those before.
use runique::axum::{body::Body, http};
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use sea_orm::QueryTrait;

use super::{
    raid_boss_changes::{SHIPPED, Shipped},
    raid_spells,
};
use crate::{enter, formulaires::TEAM_MODES, game_settings::settings};
use base_bot::relay::forward_to_bot;
use base_database::whole_row::whole_row;
use base_discord_people::present_members::{Known, known_members};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_games::{
    rpg_raid as raid, rpg_raid_assault as assault, rpg_raid_boss as boss, rpg_raid_team as team,
};
use guild_core::{access::InGuild, network::data_server};

const PAST_RAIDS: u64 = 8;
const MOST_STRIKERS: u64 = 10;
/// The size of the pictures, in pixels.
const PICTURE: u16 = 128;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinishedRaid {
    pub id: String,
    pub boss_name: String,
    pub boss_emoji: String,
    pub boss_level: i32,
    pub opens_at: String,
    pub resolved_at: Option<String>,
    pub teams: Vec<Value>,
}

/// A finished raid, with what its teams left of the boss.
fn finished(raid: &raid::Model, teams: &[team::Model]) -> FinishedRaid {
    let teams: Vec<_> = teams
        .iter()
        .filter(|team| team.raid_id == raid.id)
        .map(|team| {
            json!({
                "teamName": team.team_name,
                "totalHealth": team.total_health,
                "remainingHealth": team.remaining_health,
                "defeated": team.defeated_at.is_some(),
            })
        })
        .collect();
    FinishedRaid {
        id: raid.id.clone(),
        boss_name: raid.boss_name.clone(),
        boss_emoji: raid.boss_emoji.clone(),
        boss_level: raid.boss_level,
        opens_at: iso_date(&raid.opens_at),
        resolved_at: raid.resolved_at.as_ref().map(iso_date),
        teams: teams.clone(),
    }
}

#[derive(Serialize)]
pub struct RaidAnswer<'a> {
    pub bosses: Vec<Value>,
    pub spells: Value,
    pub state: RaidState<'a>,
    pub recap: Value,
    pub history: Vec<FinishedRaid>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaidState<'a> {
    pub enabled: bool,
    pub team_mode: &'a str,
    pub next_opens_at: Option<String>,
    pub open: Option<Value>,
    pub teams: Vec<Value>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaidContribution {
    pub user_id: String,
    pub damage: i64,
    pub assaults: i64,
    pub display_name: String,
}

/// `GET /economy/raid`: `{ bosses, spells, state, recap, history }`. A raid
/// under way hides the recap of the one before.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let bosses = boss::Entity::find()
        .filter(boss::Column::GuildId.eq(data_id.as_str()))
        .order_by_asc(boss::Column::Level)
        .order_by_asc(boss::Column::Name)
        .all(db)
        .await?;
    let is_there = |shipped: &Shipped| bosses.iter().any(|boss| boss.name == shipped.name);
    if !SHIPPED.iter().all(is_there) {
        // The bot writes the missing ones.
        return Ok(forward_to_bot(request).await);
    }

    let raids = |status: &str| {
        raid::Entity::find()
            .filter(raid::Column::GuildId.eq(data_id.as_str()))
            .filter(raid::Column::Status.eq(status))
    };
    let open = raids("OPEN").order_by_desc(raid::Column::OpensAt).one(db);
    let next = raids("SCHEDULED")
        .select_only()
        .column(raid::Column::OpensAt)
        .order_by_asc(raid::Column::OpensAt)
        .into_tuple::<NaiveDateTime>()
        .one(db);
    let past = raids("RESOLVED")
        .order_by_desc(raid::Column::ResolvedAt)
        .limit(PAST_RAIDS)
        .all(db);
    let settings = settings::of_server(db, &data_id);
    let (open, next, past, settings) = tokio::try_join!(open, next, past, settings)?;

    // The raid whose teams are shown whole: the one under way, else the last.
    let detailed = open.as_ref().or(past.first());
    let detailed_id = detailed.map_or("", |raid| raid.id.as_str());
    let raid_ids = past.iter().chain(&open).map(|raid| raid.id.as_str());
    let teams = team::Entity::find()
        .filter(team::Column::RaidId.is_in(raid_ids))
        .order_by_asc(team::Column::RemainingHealth)
        .order_by_asc(team::Column::TeamName)
        .all(db);
    let team_ids = || {
        team::Entity::find()
            .select_only()
            .column(team::Column::Id)
            .filter(team::Column::RaidId.eq(detailed_id))
            .into_query()
    };
    let assaults = assault::Entity::find()
        .select_only()
        .column(assault::Column::RaidTeamId)
        .column_as(assault::Column::Id.count(), "assaults")
        .filter(assault::Column::RaidTeamId.in_subquery(team_ids()))
        .group_by(assault::Column::RaidTeamId)
        .into_tuple::<(String, i64)>()
        .all(db);
    let strikers = async {
        if open.is_some() || past.is_empty() {
            return Ok(Vec::new());
        }
        assault::Entity::find()
            .select_only()
            .column(assault::Column::UserId)
            .column_as(assault::Column::Damage.sum(), "damage")
            .column_as(assault::Column::Id.count(), "assaults")
            .filter(assault::Column::RaidTeamId.in_subquery(team_ids()))
            .group_by(assault::Column::UserId)
            .order_by_desc(assault::Column::Damage.sum())
            .limit(MOST_STRIKERS)
            .into_tuple::<(String, Option<i64>, i64)>()
            .all(db)
            .await
    };
    let (teams, assaults, strikers) = tokio::try_join!(teams, assaults, strikers)?;

    let user_ids: Vec<&str> = strikers
        .iter()
        .map(|(user_id, ..)| user_id.as_str())
        .collect();
    let known = known_members(db, &member.guild_id, &user_ids, PICTURE).await?;
    let assaults: HashMap<String, i64> = assaults.into_iter().collect();
    let whole_teams: Vec<Value> = teams
        .iter()
        .filter(|team| team.raid_id == detailed_id)
        .map(|team| {
            let mut line = whole_row(team);
            let fought = assaults.get(&team.id).copied().unwrap_or(0);
            line["_count"] = json!({ "assaults": fought });
            line
        })
        .collect();
    let strikers: Vec<_> = strikers
        .iter()
        .map(|(user_id, damage, assaults)| {
            let name = known.get(user_id).and_then(Known::shown_here);
            let unnamed = format!("Utilisateur {user_id}");
            RaidContribution {
                user_id: user_id.to_string(),
                damage: damage.unwrap_or(0),
                assaults: *assaults,
                display_name: name.unwrap_or(&unnamed).to_string(),
            }
        })
        .collect();
    let history: Vec<_> = past.iter().map(|raid| finished(raid, &teams)).collect();
    let (teams, recap) = match (&open, past.first()) {
        (Some(_), _) => (whole_teams, Value::Null),
        (None, Some(last)) => {
            let raid = whole_row(last);
            let recap = json!({ "raid": raid, "teams": whole_teams, "strikers": strikers });
            (Vec::new(), recap)
        }
        (None, None) => (Vec::new(), Value::Null),
    };
    let bosses: Vec<Value> = bosses
        .iter()
        .map(|boss| {
            let mut line = whole_row(boss);
            line["spells"] = json!(raid_spells::of_boss(&boss.spells));
            line
        })
        .collect();
    let chosen = settings.raid_team_mode.as_str();
    let team_mode = TEAM_MODES.iter().find(|mode| **mode == chosen);
    Ok(Json(RaidAnswer {
        bosses,
        spells: raid_spells::spell_choices(),
        state: RaidState {
            enabled: settings.enabled && settings.raid_enabled,
            team_mode: team_mode.unwrap_or(&TEAM_MODES[0]),
            next_opens_at: next.as_ref().map(iso_date),
            open: open.as_ref().map(whole_row),
            teams,
        },
        recap,
        history,
    })
    .into_response())
}
