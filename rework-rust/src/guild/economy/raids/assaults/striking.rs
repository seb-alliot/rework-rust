//! An assault, fought and written at once: the energy, the health of the team and the blow,
//! all of them or none (`attackRaid`).
use runique::prelude::{serde_json::json, *};
use runique::sea_orm::{ActiveValue::Unchanged, DatabaseTransaction, TransactionTrait};
use sea_query::ExprTrait;

use super::{
    OPEN, Rewarding, Share,
    allowance::{Allowance, UnderWay},
    are_on, open_raid, teams,
};
use crate::raids::raid_spells;
use base_database::db::now;
use entities_games::{
    rpg_profile::{Column as Player, Entity as Players, Model as Character},
    rpg_raid::{self as raid, Model as Raid},
    rpg_raid_assault as assault,
    rpg_raid_team::{ActiveModel, Model as Team},
};
use guild_progression::{
    characters::GUILDS,
    objectives::Objectives,
    players::{Character as _, Playing},
    quests::{Objective, teams::of_member},
    refusals::{Refusal, Stopped},
    worth::{Belongings, Fighter},
};
use guild_rpg::{
    chance::SeededRng,
    raids::{
        assault::{Assault, Boss, Side},
        spells::Spell,
    },
};

/// A turn of an assault, as it is told.
#[derive(Clone, Debug)]
pub struct Blow {
    pub is_players: bool,
    pub damage: f64,
    /// The emoji and the name of the spell the boss cast.
    pub spell: Option<(String, String)>,
}

pub struct Report {
    pub raid: Raid,
    /// As the assault leaves it.
    pub team: Team,
    pub blows: Vec<Blow>,
    pub damage: f64,
    pub has_survived: bool,
    pub is_killing_blow: bool,
    pub assaults_left: i32,
    /// What they get when their team is paid.
    pub share: Option<Share>,
}

struct Fought {
    damage: f64,
    has_survived: bool,
    blows: Vec<Blow>,
}

pub(super) async fn strike(player: &impl Playing) -> Result<Report, Stopped> {
    let refused = |text: &'static str| Refusal::of(text, &[]);
    if !are_on(player.settings()) {
        return Err(refused("rpg_raid_panel_disabled").into());
    }
    let (db, user_id) = (player.db(), player.user_id());
    let raid = open_raid(db, player.data_id()).await?;
    let raid = raid.ok_or_else(|| refused("rpg_raid_refused_none"))?;
    // The clock of the bot closes it up to a minute late.
    if raid.closes_at <= now() {
        return Err(refused("rpg_raid_refused_closed").into());
    }
    let team = of_member(db, player.guild_id(), user_id, &raid.team_mode).await?;
    let team = team.ok_or_else(|| {
        refused(if raid.team_mode == GUILDS {
            "rpg_raid_panel_no_guild"
        } else {
            "rpg_raid_panel_no_clan"
        })
    })?;
    let size = teams::size_to_freeze(player, &raid, &team).await?;
    // Bot: `attackRaid` took the energy before creating the character or giving back what
    // time had: a newcomer and a rested player were both told they had none.
    let character = player.player().await?;
    let players = std::slice::from_ref(&character);
    let belongings = Belongings::of(db, player.settings(), players).await?;
    let fighter = belongings.fighter_of(&character);

    // The team first, then the character: a payment holds them in this order too.
    let transaction = db.begin().await?;
    if !is_still_open(&transaction, &raid).await? {
        return Err(refused("rpg_raid_refused_closed").into());
    }
    let team = teams::hold(&transaction, &raid, &team, size).await?;
    let held = character.hold(&transaction).await?;
    let allowance = raid.allowance(&transaction, user_id).await?;
    check(&transaction, &raid, &team, &held, allowance).await?;
    let fought = fight(&raid, &team, &fighter)?;
    // Whole, and never above the health left.
    let damage = fought.damage.min(f64::from(team.remaining_health)) as i32;
    let is_killing_blow = damage >= team.remaining_health;
    let team = write(&transaction, player, &raid, team, damage, &fought).await?;
    transaction.commit().await?;

    player.count(Objective::RaidAssaults, 1).await;
    if damage > 0 {
        player.count(Objective::RaidDamage, damage.into()).await;
    }
    let share = if is_killing_blow {
        share_of(player, &raid, &team).await
    } else {
        None
    };
    Ok(Report {
        assaults_left: allowance.left() - 1,
        blows: fought.blows,
        damage: fought.damage,
        has_survived: fought.has_survived,
        is_killing_blow,
        share,
        team,
        raid,
    })
}

/// Held so until the assault is written: a raid being closed waits for it, then pays it.
// Bot: written just after the raid was closed before its hour, an assault was never paid.
async fn is_still_open(transaction: &DatabaseTransaction, raid: &Raid) -> Result<bool, DbErr> {
    let open = search!(raid::Entity => Id eq raid.id.as_str(), Status eq OPEN)
        .into_select()
        .lock_shared()
        .one(transaction)
        .await?;
    Ok(open.is_some())
}

async fn check(
    transaction: &DatabaseTransaction,
    raid: &Raid,
    team: &Team,
    character: &Character,
    allowance: Allowance,
) -> Result<(), Stopped> {
    if allowance.left() == 0 {
        let text = if allowance.has_bought {
            "rpg_raid_refused_quota_bought"
        } else {
            "rpg_raid_refused_quota"
        };
        let most = [("assaults", i64::from(allowance.most))];
        return Err(Refusal::counting(text, &most).into());
    }
    if team.remaining_health <= 0 {
        return Err(Refusal::of("rpg_raid_refused_defeated", &[]).into());
    }
    // Bot: an assault begun just before the end was written once its team was paid, and
    // earned nothing.
    if team.rewarded_at.is_some() {
        return Err(Refusal::of("rpg_raid_refused_closed", &[]).into());
    }
    // Its health was set for the members it had: those who joined since don't add assaults.
    let done = search!(assault::Entity => RaidTeamId eq team.id.as_str())
        .into_select()
        .count(transaction)
        .await?;
    let each = i64::from(raid.assaults_per_member) + i64::from(raid.bought_assaults_max);
    let most = i64::from(team.member_count) * each;
    if i64::try_from(done).unwrap_or(i64::MAX) >= most {
        return Err(Refusal::of("rpg_raid_refused_team_quota", &[]).into());
    }
    if character.energy < raid.energy_cost {
        let cost = [("cost", i64::from(raid.energy_cost))];
        return Err(Refusal::counting("rpg_raid_refused_energy", &cost).into());
    }
    Ok(())
}

/// The player starts with all their health, and keeps theirs whatever happens.
fn fight(raid: &Raid, team: &Team, fighter: &Fighter) -> Result<Fought, DbErr> {
    let spells = json!(raid_spells::of_boss(&raid.boss_spells));
    let spells: Vec<Spell> =
        serde_json::from_value(spells).map_err(|error| DbErr::Json(error.to_string()))?;
    let assault = Assault {
        fighter: fighter.statistics,
        health: fighter.statistics.max_health,
        skills: &fighter.skills,
        boss: Boss {
            attack: raid.boss_attack.into(),
            defense: raid.boss_defense.into(),
            speed: raid.boss_speed.into(),
            spells: &spells,
        },
        remaining: team.remaining_health.into(),
        total: team.total_health.into(),
    };
    let end = assault.run(&mut SeededRng::unguessable());
    let blows = end.turns.iter().map(|turn| Blow {
        is_players: turn.side == Side::Player,
        damage: turn.damage,
        spell: turn
            .spell
            .map(|spell| (spell.emoji.clone(), spell.name.clone())),
    });
    Ok(Fought {
        damage: end.damage_dealt,
        has_survived: end.has_survived,
        blows: blows.collect(),
    })
}

/// Everything is held: what was checked is still true.
async fn write(
    transaction: &DatabaseTransaction,
    player: &impl Playing,
    raid: &Raid,
    team: Team,
    damage: i32,
    fought: &Fought,
) -> Result<Team, DbErr> {
    let (data_id, user_id) = (player.data_id(), player.user_id());
    Players::update_many()
        .col_expr(
            Player::Energy,
            Expr::col(Player::Energy).sub(raid.energy_cost),
        )
        .col_expr(Player::UpdatedAt, Expr::value(now()))
        .filter(Player::GuildId.eq(data_id))
        .filter(Player::UserId.eq(user_id))
        .exec(transaction)
        .await?;
    let remaining = team.remaining_health - damage;
    let is_killing_blow = remaining <= 0;
    let blow = assault::ActiveModel {
        raid_team_id: Set(team.id.clone()),
        guild_id: Set(data_id.to_string()),
        user_id: Set(user_id.to_string()),
        damage: Set(damage),
        killing_blow: Set(is_killing_blow),
        survived: Set(fought.has_survived),
        ..Default::default()
    };
    blow.insert(transaction).await?;
    let team = ActiveModel {
        id: Unchanged(team.id),
        remaining_health: Set(remaining),
        defeated_at: Set(is_killing_blow.then(now)),
        ..Default::default()
    };
    team.update(transaction).await
}

/// Pays the team, and gives the share of who struck last. The assault is written: when the
/// payment fails, the end of the raid pays the team.
async fn share_of(player: &impl Playing, raid: &Raid, team: &Team) -> Option<Share> {
    match raid.reward(player.engine(), &team.id).await {
        Ok(shares) => shares
            .into_iter()
            .find(|share| share.user_id == player.user_id()),
        Err(error) => {
            let guild_id = player.guild_id();
            tracing::error!(%error, guild_id, team_id = %team.id, "équipe de raid non payée");
            None
        }
    }
}
