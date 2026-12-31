//! What the characters are worth with everything they wear, learnt and share
//! with their guild (`loadEffectiveStats` in `combatService.ts`).
use runique::prelude::*;

use crate::game_rules;
use base_writing::sent_values::Filled;
use entities_games::{
    economy_config, rpg_guild_building as building, rpg_item as item, rpg_item_instance as copy,
    rpg_profile as player, rpg_skill_unlock as learnt, rpg_title as title,
};
use guild_rpg::{
    characters::{
        bonuses::Bonuses,
        skill_tree,
        statistics::{Character, Piece, Statistics, open_accessories, statistics},
        village::{PerkCaps, perks_of},
    },
    fighters::{
        classes::{Skill, skills_at},
        combatant::Fights,
        learnt_skills::TEACHING_NODES,
    },
};

/// The weapon and the armor, open to everyone.
const ALWAYS_OPEN: usize = 2;

/// What `players`, all of the same server, own and learnt: one query for each
/// kind of thing, whatever their number.
pub struct Belongings<'a> {
    settings: &'a economy_config::Model,
    items: HashMap<String, item::Model>,
    /// The forged copies they wear.
    copies: Vec<copy::Model>,
    learnt: Vec<learnt::Model>,
    buildings: Vec<building::Model>,
    titles: HashMap<String, title::Model>,
}

/// A player ready to fight: their numbers, and the skills of their class then those of
/// their tree.
#[derive(Clone, Debug)]
pub struct Fighter {
    pub statistics: Statistics,
    pub skills: Vec<Skill>,
}

impl Fights for Fighter {
    fn statistics(&self) -> Statistics {
        self.statistics
    }

    fn skills(&self) -> &[Skill] {
        &self.skills
    }
}

/// What a player wears, `None` for an empty slot. The slots their level
/// doesn't open yet are left out.
fn worn(player: &player::Model) -> impl Iterator<Item = &str> {
    let slots = [
        &player.weapon_id,
        &player.armor_id,
        &player.accessory_id,
        &player.accessory2_id,
        &player.accessory3_id,
    ];
    let open = ALWAYS_OPEN + open_accessories(player.level);
    let ids = slots.into_iter().take(open);
    ids.filter_map(|id| id.filled())
}

impl<'a> Belongings<'a> {
    pub async fn of(
        db: &impl ConnectionTrait,
        settings: &'a economy_config::Model,
        players: &[player::Model],
    ) -> Result<Self, DbErr> {
        let ids = || players.iter().map(|player| player.id.as_str());
        let item_ids: HashSet<&str> = players.iter().flat_map(worn).collect();
        let guild_ids = players
            .iter()
            .filter_map(|player| player.rpg_guild_id.as_deref());
        let guild_ids: HashSet<&str> = guild_ids.collect();
        let title_ids = players
            .iter()
            .filter_map(|player| player.active_title_id.as_deref());
        let title_ids: HashSet<&str> = title_ids.collect();

        let copies = copy::Entity::find()
            .filter(copy::Column::RpgProfileId.is_in(ids()))
            .filter(copy::Column::ItemId.is_in(item_ids.iter().copied()))
            .filter(copy::Column::Equipped.eq(true))
            .all(db)
            .await?;
        let items = item::Entity::find()
            .filter(item::Column::Id.is_in(item_ids))
            .all(db)
            .await?;
        let learnt = learnt::Entity::find()
            .filter(learnt::Column::RpgProfileId.is_in(ids()))
            .all(db)
            .await?;
        // A closed village gives nothing any more.
        let buildings = if settings.village_enabled {
            building::Entity::find()
                .filter(building::Column::RpgGuildId.is_in(guild_ids))
                .all(db)
                .await?
        } else {
            Vec::new()
        };
        let titles = title::Entity::find()
            .filter(title::Column::Id.is_in(title_ids))
            .all(db)
            .await?;
        Ok(Self {
            settings,
            items: items.into_iter().map(|one| (one.id.clone(), one)).collect(),
            copies,
            learnt,
            buildings,
            titles: titles
                .into_iter()
                .map(|one| (one.id.clone(), one))
                .collect(),
        })
    }

    /// What `player` is worth in a fight.
    pub fn statistics_of(&self, player: &player::Model) -> Statistics {
        let character = Character {
            attack: player.attack,
            defense: player.defense,
            speed: player.speed,
            max_health: player.max_health,
            class: player.class_name.as_deref(),
        };
        let pieces: Vec<Piece<'_>> = worn(player)
            .filter_map(|item_id| self.piece(player, item_id))
            .collect();
        statistics(&character, &pieces, &self.bonuses_of(player))
    }

    /// `player` with what they fight with.
    pub fn fighter_of(&self, player: &player::Model) -> Fighter {
        let learnt = self.learnt.iter();
        let taught = learnt
            .filter(|node| node.rpg_profile_id == player.id)
            .filter_map(|node| TEACHING_NODES.iter().find(|one| one.id == node.node_id))
            .map(|node| &node.skill)
            .filter(|skill| player.level >= skill.level_required);
        Fighter {
            statistics: self.statistics_of(player),
            skills: skills_at(player.class_name.as_deref(), player.level)
                .chain(taught)
                .copied()
                .collect(),
        }
    }

    fn piece(&self, player: &player::Model, item_id: &str) -> Option<Piece<'_>> {
        let item = self.items.get(item_id)?;
        let copy = self
            .copies
            .iter()
            .find(|copy| copy.rpg_profile_id == player.id && copy.item_id == item_id);
        Some(Piece {
            is_weapon: player.weapon_id.as_deref() == Some(item_id),
            attack: item.atk_bonus,
            defense: item.def_bonus,
            speed: item.spd_bonus,
            max_health: item.hp_bonus,
            rarity: &item.rarity,
            upgrade: copy.map_or(0, |copy| copy.upgrade),
            enchantments: copy.map(|copy| &copy.enchants),
        })
    }

    /// What the tree, the village and the title add.
    fn bonuses_of(&self, player: &player::Model) -> Bonuses {
        let learnt = self.learnt.iter();
        let learnt = learnt.filter(|node| node.rpg_profile_id == player.id);
        let mut bonuses =
            skill_tree::bonuses_of(learnt.map(|node| (node.node_id.as_str(), node.rank)));

        let buildings = self.buildings.iter();
        let buildings = buildings
            .filter(|building| Some(&building.rpg_guild_id) == player.rpg_guild_id.as_ref())
            .map(|building| (building.building_id.as_str(), building.level));
        let perks = perks_of(buildings, perk_caps(self.settings));
        bonuses.attack += perks.attack;
        bonuses.defense += perks.defense;
        bonuses.max_health += perks.max_health;

        let title = player.active_title_id.as_ref();
        if let Some(title) = title.and_then(|id| self.titles.get(id)) {
            bonuses.attack += f64::from(title.attack_bonus);
            bonuses.defense += f64::from(title.defense_bonus);
            bonuses.speed += f64::from(title.speed_bonus);
            bonuses.max_health += f64::from(title.health_bonus);
            bonuses.critical_chance += f64::from(title.crit_bonus) / 100.0;
        }
        bonuses
    }
}

/// The most a village may give, as the server set it.
pub fn perk_caps(settings: &economy_config::Model) -> PerkCaps {
    let cap = |name| game_rules::in_place(settings, name);
    PerkCaps {
        shop_discount: cap("guildShopDiscountCapPct"),
        forge_success: cap("guildForgeSuccessCapPct"),
        more_xp: cap("guildXpBonusCapPct"),
        more_coins: cap("guildCoinBonusCapPct"),
    }
}
