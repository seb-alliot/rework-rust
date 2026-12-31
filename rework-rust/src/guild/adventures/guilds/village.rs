//! The village of a guild: what its leader builds with the treasury, for all its members.
//! What the buildings give is in `guild_rpg`.
use runique::prelude::*;
use runique::{sea_orm::TransactionTrait, translation::Lang};

use super::{Fellow, missing};
use base_bot::told::business_events::{BusinessEvent, announce};
use entities_games::{
    rpg_guild::{ActiveModel, Entity, Model as Guild},
    rpg_guild_building as building,
};
use guild_economy::people::guilds::{BUILDINGS, TIERS};
use guild_progression::{
    players::{Character, Playing},
    refusals::{Refusal, Stopped},
    worth::perk_caps,
};
use guild_rpg::{
    chance::js_numbers::rounded_i32,
    characters::village::{Perks, perks_of},
};

/// What a level of a building asks.
#[derive(Clone, Copy, Debug)]
pub struct Tier {
    pub guild_level: i32,
    /// Taken from the treasury.
    pub cost: i32,
}

/// The level of the guild and the coins each level of a building asks, before the server
/// makes them dearer or cheaper.
fn asked(building_id: &str) -> [(i32, i32); 3] {
    match building_id {
        "market" => [(1, 2_000), (3, 6_000), (6, 15_000)],
        "forge" => [(2, 3_000), (4, 9_000), (7, 20_000)],
        "tavern" => [(1, 1_500), (3, 5_000), (6, 14_000)],
        "barracks" => [(2, 4_000), (5, 11_000), (8, 25_000)],
        // The vault.
        _ => [(2, 3_500), (4, 10_000), (7, 22_000)],
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Building {
    pub id: &'static str,
    pub emoji: &'static str,
}

impl Building {
    pub fn all() -> impl Iterator<Item = Self> {
        BUILDINGS.iter().map(|&(id, emoji)| Self { id, emoji })
    }

    pub fn name(self, lang: Lang) -> String {
        lang.get(&format!("bot.x5_gbuilding_{}_name", self.id))
            .into_owned()
    }

    /// What it gives at `level`, from one.
    pub fn effect(self, lang: Lang, level: i32) -> String {
        let level = Ord::min(level, TIERS);
        lang.get(&format!("bot.x5_gbuilding_{}_effect_{level}", self.id))
            .into_owned()
    }

    /// What the level after `level` asks, `None` at the last one.
    fn after(self, level: i32, player: &impl Playing) -> Option<Tier> {
        let (guild_level, cost) = *asked(self.id).get(usize::try_from(level).ok()?)?;
        let percent = f64::from(player.rule("guildBuildingCostPct"));
        let cost = rounded_i32(f64::from(cost) * percent / 100.0);
        Some(Tier {
            guild_level,
            cost: Ord::max(1, cost),
        })
    }
}

/// Why the next level can't be built now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked {
    GuildLevel,
    Treasury,
}

pub struct Next {
    pub tier: Tier,
    pub blocked: Option<Blocked>,
}

pub struct Site {
    pub building: Building,
    /// Zero until it is built.
    pub level: i32,
    /// `None` when it can't grow any more.
    pub next: Option<Next>,
}

pub struct Village {
    pub guild: Guild,
    pub sites: Vec<Site>,
    pub perks: Perks,
}

pub(crate) async fn built_by(db: &ADb, guild_id: &str) -> Result<Vec<building::Model>, DbErr> {
    search!(building::Entity => RpgGuildId eq guild_id)
        .all(db)
        .await
}

/// What the buildings give; nothing once the server closed the villages.
pub(crate) fn perks(player: &impl Playing, built: &[building::Model]) -> Perks {
    if !player.settings().village_enabled {
        return Perks::default();
    }
    let built = built
        .iter()
        .map(|one| (one.building_id.as_str(), one.level));
    perks_of(built, perk_caps(player.settings()))
}

pub async fn read(player: &impl Playing, guild_id: &str) -> Result<Village, Stopped> {
    let db = player.db();
    let guild = Entity::find_by_id(guild_id).one(db);
    let (guild, built) = tokio::try_join!(guild, built_by(db, guild_id))?;
    let guild = guild.ok_or_else(missing)?;
    let sites = Building::all().map(|building| {
        let known = built.iter().find(|one| one.building_id == building.id);
        let level = known.map_or(0, |one| one.level);
        let next = building.after(level, player).map(|tier| Next {
            tier,
            blocked: if guild.level < tier.guild_level {
                Some(Blocked::GuildLevel)
            } else if guild.treasury < tier.cost {
                Some(Blocked::Treasury)
            } else {
                None
            },
        });
        Site {
            building,
            level,
            next,
        }
    });
    Ok(Village {
        sites: sites.collect(),
        perks: perks(player, &built),
        guild,
    })
}

/// A building once it grew.
pub struct Built {
    pub building: Building,
    pub level: i32,
    /// What the treasury still holds.
    pub treasury: i32,
}

/// Builds the next level of a building, paid by the treasury. The refusals name it in
/// `lang`.
pub async fn build(player: &impl Playing, building_id: &str, lang: Lang) -> Result<Built, Stopped> {
    let Some(building) = Building::all().find(|building| building.id == building_id) else {
        return Err(Refusal::of("rpg_err_building_unknown", &[]).into());
    };
    if !player.settings().village_enabled {
        return Err(Refusal::of("rpg_err_village_closed", &[]).into());
    }
    let known = player.player().await?;
    let transaction = player.db().begin().await?;
    let character = known.hold(&transaction).await?;
    // Bot: the guild wasn't held, and two clicks read the same level: the treasury paid
    // twice for one.
    let guild = character
        .held_guild(&transaction, "rpg_err_guild_none")
        .await?;
    if guild.owner_id != character.user_id {
        return Err(Refusal::of("rpg_err_building_owner", &[]).into());
    }
    let row = search!(building::Entity =>
        RpgGuildId eq guild.id.as_str(), BuildingId eq building_id)
    .into_select()
    .one(&transaction)
    .await?;
    let level = row.as_ref().map_or(0, |row| row.level) + 1;
    let tier = grown(player, building, level, &guild, lang)?;

    match row {
        Some(row) => {
            let mut row = building::ActiveModel::from(row);
            row.level = Set(level);
            row.update(&transaction).await?;
        }
        None => {
            let row = building::ActiveModel {
                rpg_guild_id: Set(guild.id.clone()),
                building_id: Set(building_id.to_string()),
                level: Set(level),
                ..Default::default()
            };
            row.insert(&transaction).await?;
        }
    }
    let (guild_name, treasury) = (guild.name.clone(), guild.treasury - tier.cost);
    let mut paid = ActiveModel::from(guild);
    paid.treasury = Set(treasury);
    paid.update(&transaction).await?;
    transaction.commit().await?;

    let told = BusinessEvent::RpgGuildBuilding {
        user_id: player.user_id().to_string(),
        guild_name,
        // The automations of the servers were written with this name.
        building_name: building.name(Lang::Fr),
        level: level.into(),
        cost: tier.cost.into(),
    };
    announce(player.guild_id(), &told);
    Ok(Built {
        building,
        level,
        treasury,
    })
}

/// What `level` asks, once `guild` can have it.
fn grown(
    player: &impl Playing,
    building: Building,
    level: i32,
    guild: &Guild,
    lang: Lang,
) -> Result<Tier, Refusal> {
    let name = building.name(lang);
    let Some(tier) = building.after(level - 1, player) else {
        let most = TIERS.to_string();
        let values = [("building", name.as_str()), ("max", most.as_str())];
        return Err(Refusal::of("rpg_err_building_max", &values));
    };
    let level = level.to_string();
    if guild.level < tier.guild_level {
        let (required, current) = (tier.guild_level.to_string(), guild.level.to_string());
        let values = [
            ("building", name.as_str()),
            ("level", level.as_str()),
            ("required", required.as_str()),
            ("current", current.as_str()),
        ];
        return Err(Refusal::of("rpg_err_building_guild_level", &values));
    }
    if guild.treasury < tier.cost {
        let (cost, treasury) = (tier.cost.to_string(), guild.treasury.to_string());
        let values = [
            ("building", name.as_str()),
            ("level", level.as_str()),
            ("cost", cost.as_str()),
            ("treasury", treasury.as_str()),
        ];
        return Err(Refusal::of("rpg_err_building_cost", &values));
    }
    Ok(tier)
}
