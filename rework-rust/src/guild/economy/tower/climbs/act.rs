//! One action on a climb, or its end asked for (`actTowerRun`, `abandonTowerRun`).
use std::ops::ControlFlow;

use runique::prelude::*;
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use sea_query::ExprTrait;

use super::{
    ACTIVE, Ending, HiddenRoom, Mode, Settlement, UnderWay, clan_week, discoveries, ghosts,
    refused, refused_action, under_way::at_version, unreadable,
};
use crate::{
    creatures::known_monsters::{Bestiary, Creature},
    tower::simulation,
};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use entities_games::{rpg_tower_config as tower, rpg_tower_run as run};
use guild_progression::{
    objectives::Objectives, players::Playing, quests::Objective, refusals::Stopped,
};
use guild_rpg::tower::engine::{
    Action, Refusal, Surroundings, play,
    state::{ClimbState, Phase},
};

/// What an action did.
pub struct Acted {
    /// The climb as it goes on, `None` once it is over.
    pub climb: Option<UnderWay>,
    pub settled: Option<Settlement>,
    /// The trapped rooms the player had never met.
    pub discovered: Vec<HiddenRoom>,
}

impl Acted {
    const fn over(settled: Settlement, discovered: Vec<HiddenRoom>) -> Self {
        Self {
            climb: None,
            settled: Some(settled),
            discovered,
        }
    }
}

/// What came of writing an action.
enum Written {
    Done,
    /// Somebody else took this ghost first: nothing was written.
    GhostGone(String),
}

pub(super) async fn leave(player: &impl Playing, version: i32) -> Result<Settlement, Stopped> {
    let climb = match at_version(player, version).await? {
        ControlFlow::Break(settled) => return Ok(settled),
        ControlFlow::Continue(climb) => climb,
    };
    if climb.climb.phase == Phase::Combat {
        return Err(refused("tower_refused_in_combat").into());
    }
    Ok(climb.settle(player, Ending::Left, false).await?)
}

pub(super) async fn act(
    player: &impl Playing,
    version: i32,
    action: &Action,
) -> Result<Acted, Stopped> {
    let mut under_way = match at_version(player, version).await? {
        ControlFlow::Break(settled) => return Ok(Acted::over(settled, Vec::new())),
        ControlFlow::Continue(climb) => climb,
    };
    let db = player.db();
    let is_clan = under_way.mode() == Mode::Clan;
    if is_clan && clan_week::is_over(db, under_way.run.clan_event_id.as_deref()).await? {
        let settled = under_way.settle(player, Ending::Left, false).await?;
        return Ok(Acted::over(settled, Vec::new()));
    }
    // Read now: other players drink there and give to it.
    under_way.climb.fountain_pool = under_way.tower.fountain_gold().into();
    if is_clan && *action == Action::Donate {
        return Err(refused_action(Refusal::WrongPhase).into());
    }
    let played = Played::of(player, under_way, action).await?;
    played.follow(player).await
}

/// An action that is written, and the climb before it.
struct Played {
    before: ClimbState,
    /// The floor it was played on.
    floor: i32,
    after: UnderWay,
    is_dead: bool,
}

impl Played {
    async fn of(
        player: &impl Playing,
        mut under_way: UnderWay,
        action: &Action,
    ) -> Result<Self, Stopped> {
        let bestiary = Bestiary::<Creature>::complete(player.db(), player.data_id()).await?;
        let foes = simulation::foes(&bestiary);
        let rules = under_way.tower.climb_rules()?;
        let floors = Arc::clone(&under_way.tower.floors);
        let around = Surroundings {
            rules: &rules,
            foes: &foes,
            drawings: match under_way.mode() {
                // Its floors are always generated.
                Mode::Daily => &[],
                Mode::Classic | Mode::Clan => floors.as_slice(),
            },
        };
        let floor = under_way.run.floor;
        loop {
            let step = play(&under_way.climb, floor, action, around).map_err(refused_action)?;
            let mut climb = step.state;
            if step.floor != floor {
                arrive(player, &under_way.run, step.floor, &mut climb).await?;
            }
            let ghost = climb.ghost_taken.take();
            let poured = std::mem::take(&mut climb.fountain_delta);
            match write(player, &under_way, &climb, step.floor, ghost, poured).await? {
                Written::Done => {}
                Written::GhostGone(ghost) => {
                    // Its room is played again without it, with the same luck.
                    if let Some(place) = &mut under_way.climb.map {
                        place.ghosts.retain(|left| left.run_id != ghost);
                    }
                    continue;
                }
            }
            let UnderWay {
                mut run,
                climb: before,
                tower,
            } = under_way;
            run.floor = step.floor;
            run.version += 1;
            run.last_action_at = now();
            run.shards_earned = climb.shards as i32;
            return Ok(Self {
                before,
                floor,
                after: UnderWay { run, climb, tower },
                is_dead: step.is_dead,
            });
        }
    }

    /// What follows an action once it is written, and never undoes it.
    async fn follow(self, player: &impl Playing) -> Result<Acted, Stopped> {
        let (db, before, after) = (player.db(), &self.before, &self.after);
        let climbed = after.climb.floors_cleared - before.floors_cleared;
        clan_week::record(db, after, before, self.floor).await;
        if climbed > 0 {
            let event = BusinessEvent::RpgTowerClimbed {
                user_id: player.user_id().to_string(),
                before: before.floors_cleared.into(),
                after: after.climb.floors_cleared.into(),
            };
            announce(player.guild_id(), &event);
        }
        let guardians = after.climb.boss_kills - before.boss_kills;
        let monsters = after.climb.kills - before.kills - guardians;
        for (objective, count) in [
            (Objective::TowerFloors, climbed),
            (Objective::TowerMonsterKills, monsters),
            (Objective::TowerBossKills, guardians),
        ] {
            if count > 0 {
                player.count(objective, count.into()).await;
            }
        }
        let met = discoveries::met(before, &after.climb);
        let discovered = discoveries::record(db, &after.run.profile_id, met).await;
        if self.is_dead {
            let settled = self.after.settle(player, Ending::Dead, false).await?;
            return Ok(Acted::over(settled, discovered));
        }
        Ok(Acted {
            climb: Some(self.after),
            settled: None,
            discovered,
        })
    }
}

/// Puts on the floor just reached those who fell there, or what the clan conquered.
// Bot: the ghosts only came when the map changed. On a tower that starts again on its only
// floor, there were none after the first.
async fn arrive(
    player: &impl Playing,
    run: &run::Model,
    floor: i32,
    climb: &mut ClimbState,
) -> Result<(), DbErr> {
    match Mode::of(run) {
        Mode::Classic => ghosts::put(player, climb).await?,
        Mode::Daily => {}
        Mode::Clan => {
            if let (Some(event_id), Some(clan_id)) = (&run.clan_event_id, &run.clan_id) {
                clan_week::put_conquests(player.db(), event_id, clan_id, floor, climb).await;
            }
        }
    }
    Ok(())
}

/// The action, the ghost it found and the common fountain are written together or not at
/// all.
async fn write(
    player: &impl Playing,
    under_way: &UnderWay,
    climb: &ClimbState,
    floor: i32,
    ghost: Option<String>,
    poured: f64,
) -> Result<Written, Stopped> {
    let run = &under_way.run;
    let state = serde_json::to_value(climb).map_err(unreadable)?;
    let transaction = player.db().begin().await?;
    let written = run::Entity::update_many()
        .col_expr(run::Column::State, Expr::value(state))
        .col_expr(run::Column::Floor, Expr::value(floor))
        .col_expr(run::Column::Version, Expr::value(run.version + 1))
        .col_expr(run::Column::LastActionAt, Expr::value(now()))
        .col_expr(run::Column::ShardsEarned, Expr::value(climb.shards as i32))
        .filter(run::Column::Id.eq(run.id.as_str()))
        .filter(run::Column::Status.eq(ACTIVE))
        .filter(run::Column::Version.eq(run.version))
        .exec(&transaction)
        .await?;
    if written.rows_affected == 0 {
        return Err(refused("tower_refused_stale").into());
    }
    if let Some(ghost) = ghost
        && !claim(&transaction, &ghost, player.user_id()).await?
    {
        return Ok(Written::GhostGone(ghost));
    }
    if poured != 0.0
        && under_way.mode() != Mode::Clan
        && !pour(&transaction, player.guild_id(), poured as i32).await?
    {
        return Err(refused_action(Refusal::FountainDry).into());
    }
    transaction.commit().await?;
    Ok(Written::Done)
}

/// Takes the gear of who fell; `false` when another player did before.
// Bot: it was marked once the action was written, and two players both had it.
async fn claim(
    transaction: &DatabaseTransaction,
    run_id: &str,
    user_id: &str,
) -> Result<bool, DbErr> {
    let claimed = run::Entity::update_many()
        .col_expr(run::Column::GhostClaimedBy, Expr::value(user_id))
        .filter(run::Column::Id.eq(run_id))
        .filter(run::Column::GhostClaimedBy.is_null())
        .exec(transaction)
        .await?;
    Ok(claimed.rows_affected > 0)
}

/// Adds gold to the fountain of the server, or takes some; `false` when it holds too
/// little.
async fn pour(transaction: &DatabaseTransaction, guild_id: &str, gold: i32) -> Result<bool, DbErr> {
    let held = tower::Column::FountainGold;
    let poured = tower::Entity::update_many()
        .col_expr(held, Expr::col(held).add(gold))
        .col_expr(tower::Column::UpdatedAt, Expr::value(now()))
        .filter(tower::Column::GuildId.eq(guild_id))
        .filter(Expr::col(held).gte(-gold))
        .exec(transaction)
        .await?;
    Ok(poured.rows_affected > 0)
}
