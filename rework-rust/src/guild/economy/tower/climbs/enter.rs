//! Entering the Tower (`startTowerRun`).
use runique::prelude::*;
use runique::sea_orm::{ActiveValue::Unchanged, TransactionTrait};

use super::{
    ACTIVE, Climbing, Entry, Found, Mode, PlayedTower, UnderWay,
    clan_week::{ClanWeek, put_conquests},
    day_of, ghosts, idle, refused, unreadable,
};
use crate::tower::simulation::new_seed;
use entities_games::{rpg_tower_profile as climber, rpg_tower_run as run};
use guild_progression::{
    players::Playing,
    refusals::{Refusal, Stopped},
};
use guild_rpg::tower::{
    choices::{FloorsAfter, Heat},
    engine::{NewClimb, new_climb, state::ClimbState},
    numbers::{
        daily::{challenge, next_streak, seed_of},
        skills::TowerSkill,
    },
};

#[derive(Clone, Copy, Debug)]
pub enum Ascent {
    /// The place of each skill bought in those of [`Entry`], and of each curse chosen, are
    /// the bits of the masks.
    Classic {
        skill_mask: i32,
        heat_mask: i32,
    },
    /// The one of the day: the same for everybody, with a ranking of its own.
    Daily,
    Clan,
}

impl Ascent {
    const fn mode(self) -> Mode {
        match self {
            Self::Classic { .. } => Mode::Classic,
            Self::Daily => Mode::Daily,
            Self::Clan => Mode::Clan,
        }
    }
}

/// What a climb is made of before anything is written.
struct Prepared {
    tower: PlayedTower,
    climb: ClimbState,
    skills_price: i32,
    /// The day or the attempt it counts for, which is played once.
    key: Option<String>,
    /// Played for a clan: its week, and the clan.
    clan: Option<(ClanWeek, String)>,
}

pub(super) async fn enter(player: &impl Playing, ascent: Ascent) -> Result<UnderWay, Stopped> {
    let (db, guild_id) = (player.db(), player.guild_id());
    let plain = PlayedTower::of_server(db, guild_id).await?;
    if !plain.is_open(player.settings()) {
        return Err(refused("tower_refused_disabled").into());
    }
    match player.climb().await? {
        Found::Nothing => {}
        Found::UnderWay(_) => return Err(refused("tower_refused_active").into()),
        // Told on their next visit: this screen opens on the new climb.
        Found::Expired(settled) => idle::keep(player, *settled).await,
    }
    let climber = player.climber().await?;
    let prepared = match ascent {
        Ascent::Classic {
            skill_mask,
            heat_mask,
        } => classic(player, plain, skill_mask, heat_mask).await?,
        Ascent::Daily => daily(player, plain).await?,
        Ascent::Clan => for_clan(player).await?,
    };
    write(player, &climber.id, ascent.mode(), prepared).await
}

async fn classic(
    player: &impl Playing,
    tower: PlayedTower,
    skill_mask: i32,
    heat_mask: i32,
) -> Result<Prepared, Stopped> {
    let entry = player.entry(&tower, false).await?;
    let price = tower.rules().skill_price;
    let has_bit = |place: u32| skill_mask & 1_i32.wrapping_shl(place) != 0;
    let skills = (0..).zip(entry.skills.iter());
    let (bought, left): (Vec<_>, Vec<_>) = skills.partition(|(place, _)| has_bit(*place));
    let of = |skills: Vec<(u32, &TowerSkill)>| -> Vec<TowerSkill> {
        skills.into_iter().map(|(_, skill)| skill.clone()).collect()
    };
    let (skills, skill_pool) = (of(bought), of(left));
    let seed = new_seed();
    let mut new = on_equal_terms(entry, seed, &tower)?;
    new.skills = skills;
    new.skill_pool = skill_pool;
    new.heat = Heat::of_mask(heat_mask);
    let mut climb = new_climb(new);
    ghosts::put(player, &mut climb).await?;
    Ok(Prepared {
        skills_price: climb.skills.iter().map(|skill| skill.price(price)).sum(),
        climb,
        tower,
        key: None,
        clan: None,
    })
}

/// A climb without any skill nor curse, on the floors of the tower.
fn on_equal_terms(entry: Entry, seed: i32, tower: &PlayedTower) -> Result<NewClimb, DbErr> {
    let rules = tower.climb_rules()?;
    Ok(NewClimb {
        base: entry.stats,
        skills: Vec::new(),
        skill_pool: Vec::new(),
        heat: Vec::new(),
        potions: entry.potions,
        gold: entry.gold,
        fortune: entry.fortune,
        seed,
        luck_seed: None,
        floor: Some(rules.floor_at(&tower.floors, 1, seed)),
        rules,
    })
}

/// Always on generated floors: a new map each day, the same for everybody.
async fn daily(player: &impl Playing, tower: PlayedTower) -> Result<Prepared, Stopped> {
    if !tower.rules().daily_enabled {
        return Err(refused("tower_refused_daily_disabled").into());
    }
    let entry = player.entry(&tower, true).await?;
    let guild_id = player.guild_id();
    let day = day_of(player.db(), guild_id).await?.to_string();
    let seed = seed_of(guild_id, &day);
    let (mood, curse) = challenge(guild_id, &day);
    let mut new = on_equal_terms(entry, seed, &tower)?;
    new.rules.floors_after = FloorsAfter::Generate;
    new.rules.generated_fog = true;
    new.rules.floor_modifier = Some(mood);
    new.floor = Some(new.rules.floor_at(&[], 1, seed));
    new.heat = vec![curse];
    Ok(Prepared {
        climb: new_climb(new),
        tower,
        skills_price: 0,
        key: Some(day),
        clan: None,
    })
}

/// The floors follow the number of the week, so that the clan conquers them on the same
/// maps; the luck of the fights changes every day, and for each player.
async fn for_clan(player: &impl Playing) -> Result<Prepared, Stopped> {
    let db = player.db();
    let (week, clan_id) = ClanWeek::to_enter(player).await?;
    let tower = PlayedTower::of_clans(db, player.guild_id()).await?;
    let entry = player.entry(&tower, true).await?;
    let seed = week.event.seed;
    let mut new = on_equal_terms(entry, seed, &tower)?;
    new.base = week.bonus.strengthen(new.base);
    new.potions += week.bonus.potions;
    let whose = format!("{seed}:{}", player.user_id());
    new.luck_seed = Some(seed_of(&whose, &week.attempt));
    let mut climb = new_climb(new);
    put_conquests(db, &week.event.id, &clan_id, 1, &mut climb).await;
    Ok(Prepared {
        climb,
        tower,
        skills_price: 0,
        key: Some(week.attempt.clone()),
        clan: Some((week, clan_id)),
    })
}

/// Opens the climb. The climber is held: two clicks would each open one.
async fn write(
    player: &impl Playing,
    climber_id: &str,
    mode: Mode,
    prepared: Prepared,
) -> Result<UnderWay, Stopped> {
    let Prepared {
        tower,
        climb,
        skills_price,
        key,
        clan,
    } = prepared;
    let transaction = player.db().begin().await?;
    let climber = climber::Entity::find_by_id(climber_id)
        .lock_exclusive()
        .one(&transaction)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("rpg_tower_profiles {climber_id}")))?;
    let under_way = search!(run::Entity => ProfileId eq climber_id, Status eq ACTIVE)
        .into_select()
        .count(&transaction)
        .await?;
    if under_way > 0 {
        return Err(refused("tower_refused_active").into());
    }
    if let Some(key) = &key
        && has_played(&transaction, climber_id, mode, key).await?
    {
        return Err(already_played(clan.as_ref().map(|(week, _)| week)).into());
    }
    if climber.shards < skills_price {
        let numbers = [
            ("price", i64::from(skills_price)),
            ("balance", i64::from(climber.shards)),
        ];
        return Err(Refusal::counting("tower_refused_shards", &numbers).into());
    }
    let (event_id, clan_id) = clan.map(|(week, clan_id)| (week.event.id, clan_id)).unzip();
    let state = serde_json::to_value(&climb).map_err(unreadable)?;
    let run = run::ActiveModel {
        profile_id: Set(climber_id.to_string()),
        guild_id: Set(player.data_id().to_string()),
        user_id: Set(player.user_id().to_string()),
        state: Set(state),
        mode: Set(mode.name().to_string()),
        daily_key: Set(key.clone()),
        clan_event_id: Set(event_id),
        clan_id: Set(clan_id),
        ..<run::ActiveModel as Default>::default()
    };
    let mut run = run.insert(&transaction).await?;
    run.state.take();
    let mut changed = climber::ActiveModel {
        id: Unchanged(climber.id),
        total_runs: Set(climber.total_runs + 1),
        shards: Set(climber.shards - skills_price),
        ..<climber::ActiveModel as Default>::default()
    };
    if mode == Mode::Daily
        && let Some(key) = key
        && let Some(day) = as_day(&key)
    {
        // The days in a row count from the start of the climb.
        let last = climber.daily_last_key.as_deref().and_then(as_day);
        changed.daily_streak = Set(next_streak(climber.daily_streak, last, day));
        changed.daily_last_key = Set(Some(key));
    }
    changed.update(&transaction).await?;
    transaction.commit().await?;
    Ok(UnderWay { run, climb, tower })
}

fn as_day(key: &str) -> Option<NaiveDate> {
    key.parse().ok()
}

fn already_played(week: Option<&ClanWeek>) -> Refusal {
    let Some(week) = week else {
        return refused("tower_refused_daily_done");
    };
    match week.next {
        Some(next) => {
            let next = format!("<t:{}:R>", next.and_utc().timestamp());
            Refusal::of("tower_refused_clan_done", &[("next", &next)])
        }
        None => refused("tower_refused_clan_done_last"),
    }
}

/// Whether the climber already had their climb of this day, or this attempt for their clan.
pub(super) async fn has_played(
    db: &impl ConnectionTrait,
    climber_id: &str,
    mode: Mode,
    key: &str,
) -> Result<bool, DbErr> {
    let played = search!(run::Entity =>
        ProfileId eq climber_id, Mode eq mode.name(), DailyKey eq key)
    .into_select()
    .count(db)
    .await?;
    Ok(played > 0)
}
