//! `GET /economy/raid`: the bosses the whole server fights, the raid under way
//! or how the last one went, and those before.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::QueryTrait,
    translation::tf,
};
use sea_query::{IntoCondition, SelectStatement};
use std::borrow::Cow;

use super::{
    raid_answers::{
        AssaultCount, RaidAnswer, RaidContribution, RaidRecap, RaidState, TeamCounts, finished,
    },
    raid_boss_changes::{SHIPPED, Shipped, write_missing},
    raid_spells,
};
use crate::{
    WithRow, enter,
    formulaires::{TEAM_MODES, adventure::raid_spells::SPELLS},
    game_settings::settings,
};
use base_database::whole_row::whole_row;
use base_discord_people::present_members::{Known, known_members};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_games::{
    rpg_raid as raid, rpg_raid_assault as assault, rpg_raid_boss as boss, rpg_raid_team as team,
};
use guild_core::{access::InGuild, network::data_server_of};

const PAST_RAIDS: u64 = 8;
pub(super) const MOST_STRIKERS: u64 = 10;
/// The size of the pictures, in pixels.
const PICTURE: u16 = 128;

/// The raids of a server: the one under way, when the next one opens, and the
/// last ones.
struct Raids {
    open: Option<raid::Model>,
    next: Option<NaiveDateTime>,
    past: Vec<raid::Model>,
}

impl Raids {
    async fn of_server(db: &ADb, data_id: &str) -> Result<Self, DbErr> {
        let raids = |status: &str| {
            search!(raid::Entity => GuildId eq data_id, Status eq status).into_select()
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
        let (open, next, past) = tokio::try_join!(open, next, past)?;
        Ok(Self { open, next, past })
    }

    /// The raid whose teams are shown whole: the one under way, else the last.
    fn detailed_id(&self) -> &str {
        let detailed = self.open.as_ref().or(self.past.first());
        detailed.map_or("", |raid| raid.id.as_str())
    }
}

/// A member, the damage they dealt and how many times they struck.
pub type Striker = (String, Option<i64>, i64);

/// The teams that fought the raid `raid_id`, to look for their assaults.
pub(super) fn teams_of(raid_id: &str) -> SelectStatement {
    team::Entity::find()
        .select_only()
        .column(team::Column::Id)
        .filter(team::Column::RaidId.eq(raid_id))
        .into_query()
}

/// Who struck the hardest in the raid `raid_id`.
pub async fn strikers_of(db: &ADb, raid_id: &str) -> Result<Vec<Striker>, DbErr> {
    let of_raid = assault::Column::RaidTeamId.in_subquery(teams_of(raid_id));
    hardest_strikers(db, of_raid).await
}

/// Who struck the hardest `among` some assaults.
pub(super) async fn hardest_strikers(
    db: &ADb,
    among: impl IntoCondition,
) -> Result<Vec<Striker>, DbErr> {
    assault::Entity::find()
        .select_only()
        .column(assault::Column::UserId)
        .column_as(assault::Column::Damage.sum(), "damage")
        .column_as(assault::Column::Id.count(), "assaults")
        .filter(among)
        .group_by(assault::Column::UserId)
        .order_by_desc(assault::Column::Damage.sum())
        .limit(MOST_STRIKERS)
        .into_tuple()
        .all(db)
        .await
}

/// How the raids were fought.
struct Fights {
    /// The teams of every raid.
    teams: Vec<team::Model>,
    /// The assaults of each team of the detailed raid.
    assaults: HashMap<String, i64>,
    /// Who struck the hardest in the last raid, once none is under way.
    strikers: Vec<Striker>,
}

impl Fights {
    async fn of(db: &ADb, raids: &Raids) -> Result<Self, DbErr> {
        let raid_ids: Vec<&str> = raids
            .past
            .iter()
            .chain(&raids.open)
            .map(|raid| raid.id.as_str())
            .collect();
        let teams = search!(team::Entity =>
            RaidId in (raid_ids), asc RemainingHealth, asc TeamName)
        .all(db);
        let assaults = assault::Entity::find()
            .select_only()
            .column(assault::Column::RaidTeamId)
            .column_as(assault::Column::Id.count(), "assaults")
            .filter(assault::Column::RaidTeamId.in_subquery(teams_of(raids.detailed_id())))
            .group_by(assault::Column::RaidTeamId)
            .into_tuple::<(String, i64)>()
            .all(db);
        let strikers = async {
            if raids.open.is_some() || raids.past.is_empty() {
                return Ok(Vec::new());
            }
            strikers_of(db, raids.detailed_id()).await
        };
        let (teams, assaults, strikers) = tokio::try_join!(teams, assaults, strikers)?;
        Ok(Self {
            teams,
            assaults: assaults.into_iter().collect(),
            strikers,
        })
    }

    /// The teams of the raid `raid_id`, whole.
    fn whole_teams(&self, raid_id: &str) -> Vec<WithRow<TeamCounts>> {
        let teams = self.teams.iter().filter(|team| team.raid_id == raid_id);
        let whole = teams.map(|team| WithRow {
            row: whole_row(team),
            more: TeamCounts {
                count: AssaultCount {
                    assaults: self.assaults.get(&team.id).copied().unwrap_or(0),
                },
            },
        });
        whole.collect()
    }
}

async fn bosses_of(db: &ADb, data_id: &str) -> Result<Vec<boss::Model>, DbErr> {
    search!(boss::Entity => GuildId eq data_id, asc Level, asc Name)
        .all(db)
        .await
}

/// `GET /economy/raid`: `{ bosses, spells, state, recap, history }`. A raid
/// under way hides the recap of the one before.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, raid::Entity).await;

    let bosses = bosses_of(db, &data_id);
    let raids = Raids::of_server(db, &data_id);
    let (bosses, raids) = tokio::try_join!(bosses, raids)?;
    let is_there = |shipped: &Shipped| bosses.iter().any(|boss| boss.name == shipped.name);
    // An empty page would look as if every boss had to be written by hand.
    let bosses = if SHIPPED.iter().all(is_there) {
        bosses
    } else {
        write_missing(db, &data_id).await?;
        bosses_of(db, &data_id).await?
    };
    let settings = settings::of_server(db, &data_id);
    let (fights, settings) = tokio::try_join!(Fights::of(db, &raids), settings)?;

    let user_ids: Vec<&str> = fights
        .strikers
        .iter()
        .map(|(user_id, ..)| user_id.as_str())
        .collect();
    let known = known_members(db, &member.guild_id, &user_ids, PICTURE).await?;
    let whole_teams = fights.whole_teams(raids.detailed_id());
    let (teams, recap) = match (&raids.open, raids.past.first()) {
        (Some(_), _) => (whole_teams, None),
        (None, Some(last)) => {
            let strikers = fights.strikers.iter().map(|(user_id, damage, assaults)| {
                let name = known.get(user_id).and_then(Known::shown_here);
                RaidContribution {
                    user_id,
                    damage: damage.unwrap_or(0),
                    assaults: *assaults,
                    display_name: name
                        .map_or_else(|| tf("api.unnamed_user", &[user_id]).into(), Cow::Borrowed),
                }
            });
            let recap = RaidRecap {
                raid: whole_row(last),
                teams: whole_teams,
                strikers: strikers.collect(),
            };
            (Vec::new(), Some(recap))
        }
        (None, None) => (Vec::new(), None),
    };
    let history = raids.past.iter();
    let history = history.map(|raid| finished(raid, &fights.teams)).collect();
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
        spells: &SPELLS,
        state: RaidState {
            enabled: settings.enabled && settings.raid_enabled,
            team_mode: team_mode.unwrap_or(&TEAM_MODES[0]),
            next_opens_at: raids.next.as_ref().map(iso_date),
            open: raids.open.as_ref().map(whole_row),
            teams,
        },
        recap,
        history,
    })
    .into_response())
}
