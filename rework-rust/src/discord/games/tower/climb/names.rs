//! What the bot calls all that is met in the Tower. The names of the engine are those of
//! the texts: `WARP_A` is told by `tower_room_warp_a`.
use discord_game_screens::Seat;
use guild_economy::tower::climbs::HiddenRoom;
use guild_rpg::tower::{
    choices::{EventId, FoeRank, Heat, Mechanic, Mood, Perk, RoomKind, Trait},
    engine::{FAMINE_HEAL, FEROCITY, GREED, state::Door},
    map::Direction,
    numbers::{blessings::blessing, gear::Slot, prices, skills::TowerSkill},
};

use crate::home::look::TowerLook;
use guild_rpg::chance::js_numbers::rounded;

/// What the player believes they see: a mimic passes for a chest, an ambush and the lair of
/// a wandering monster for corridors.
pub const fn disguised(room: RoomKind) -> RoomKind {
    match room {
        RoomKind::Mimic => RoomKind::Chest,
        RoomKind::Ambush | RoomKind::Wanderer => RoomKind::Empty,
        other => other,
    }
}

pub const fn door_icon(door: Door) -> &'static str {
    match door {
        Door::Combat => "rpgFight",
        Door::Elite => "rpgBoss",
        Door::Treasure => "rpgChest",
        Door::Campfire => "rpgRest",
        Door::Merchant => "rpgShop",
        Door::Event => "rpgMap",
        Door::Boss => "crown",
    }
}

pub const fn room_icon(room: RoomKind) -> &'static str {
    use RoomKind::*;
    match room {
        Start | Well | Entrance => "rpgDoor",
        Monster => "rpgFight",
        Elite => "rpgBoss",
        Boss => "crown",
        Stairs | Exit | Collapse => "rpgUp",
        Toll => "coins",
        Fountain => "rpgPotion",
        Prisoner => "rpgKey",
        Oracle => "star",
        Trial => "rpgWar",
        Gate => "rpgTower",
        Seal => "rpgShard",
        Chest | Mimic => "rpgChest",
        Campfire => "rpgRest",
        Merchant => "rpgShop",
        Shrine => "rpgEnchant",
        Event => "rpgMap",
        Mercenary => "rpgClan",
        Mentor => "rpgXp",
        Trap => "warning",
        WarpA | WarpB => "rpgTravel",
        Ambush | Wanderer | Empty => "dot",
    }
}

pub const fn direction_icon(direction: Direction) -> &'static str {
    match direction {
        Direction::N => "rpgUp",
        Direction::E => "rpgNext",
        Direction::S => "rpgDown",
        Direction::W => "rpgPrev",
        Direction::Warp => "rpgTravel",
    }
}

pub const fn trait_icon(one: Trait) -> &'static str {
    match one {
        Trait::Armored => "rpgArmor",
        Trait::Vampiric => "rpgHp",
        Trait::Swift => "rpgSpd",
        Trait::Thorny => "shield",
        Trait::Berserk => "rpgAtk",
        Trait::Regenerating => "rpgRest",
    }
}

pub const fn slot_icon(slot: Slot) -> &'static str {
    match slot {
        Slot::Weapon => "rpgSword",
        Slot::Armor => "rpgArmor",
        Slot::Relic => "rpgAccessory",
    }
}

const fn door_name(door: Door) -> &'static str {
    match door {
        Door::Combat => "tower_door_combat",
        Door::Elite => "tower_door_elite",
        Door::Treasure => "tower_door_treasure",
        Door::Campfire => "tower_door_campfire",
        Door::Merchant => "tower_door_merchant",
        Door::Event => "tower_door_event",
        Door::Boss => "tower_door_boss",
    }
}

/// The rooms named like the doors of a climb without any map.
const fn as_door(room: RoomKind) -> Option<Door> {
    Some(match room {
        RoomKind::Monster => Door::Combat,
        RoomKind::Elite => Door::Elite,
        RoomKind::Boss => Door::Boss,
        RoomKind::Chest => Door::Treasure,
        RoomKind::Campfire => Door::Campfire,
        RoomKind::Merchant => Door::Merchant,
        RoomKind::Event => Door::Event,
        _ => return None,
    })
}

pub trait TowerNames: TowerLook {
    /// The text `family` holds about `name`, as the engine writes it.
    fn named(&self, family: &str, name: &str) -> String {
        let text = format!("tower_{family}_{}", name.to_lowercase());
        self.told(&text, &[])
    }

    fn about(&self, family: &str, name: &str) -> String {
        let text = format!("tower_{family}_{}_desc", name.to_lowercase());
        self.told(&text, &[])
    }

    fn door(&self, door: Door) -> String {
        self.told(door_name(door), &[])
    }

    fn door_about(&self, door: Door) -> String {
        self.told(&format!("{}_desc", door_name(door)), &[])
    }

    fn room(&self, room: RoomKind) -> String {
        let room = disguised(room);
        match as_door(room) {
            Some(door) => self.door(door),
            None => self.named("room", room.name()),
        }
    }

    /// What a room does; `waves` only counts for a trial.
    fn room_about(&self, room: RoomKind, waves: i32) -> String {
        use RoomKind::*;
        let text = match disguised(room) {
            Monster => return self.door_about(Door::Combat),
            Elite => return self.door_about(Door::Elite),
            Merchant => return self.door_about(Door::Merchant),
            Event => return self.door_about(Door::Event),
            Trial => return self.told("tower_room_trial_desc", &[("waves", &waves)]),
            Well | Entrance => "tower_room_entry_desc",
            WarpA | WarpB => "tower_room_warp_desc",
            other => return self.about("room", other.name()),
        };
        self.told(text, &[])
    }

    /// Empty for a floor without any mood.
    fn mood(&self, mood: Mood) -> String {
        if mood == Mood::None {
            return String::new();
        }
        self.named("modifier", mood.name())
    }

    fn mood_about(&self, mood: Mood) -> String {
        if mood == Mood::None {
            return String::new();
        }
        self.about("modifier", mood.name())
    }

    fn heat(&self, heat: Heat) -> String {
        self.named("heat", heat.name())
    }

    fn heat_about(&self, heat: Heat) -> String {
        let change = match heat {
            Heat::Ferocious => FEROCITY - 1.0,
            Heat::Famine => 1.0 - FAMINE_HEAL,
            Heat::Greed => GREED - 1.0,
            Heat::Dry => return self.about("heat", heat.name()),
        };
        let text = format!("tower_heat_{}_desc", heat.name().to_lowercase());
        self.told(&text, &[("percent", &rounded(change * 100.0))])
    }

    /// In bold with its icon, then what it does.
    fn trait_line(&self, one: Trait) -> String {
        let (icon, name) = (self.icon(trait_icon(one)), one.name());
        let (name, about) = (self.named("trait", name), self.about("trait", name));
        format!("{icon} **{name}** : {about}")
    }

    fn mechanic_line(&self, mechanic: Mechanic) -> String {
        let (icon, name) = (self.icon("crown"), mechanic.name());
        let (name, about) = (self.named("mechanic", name), self.about("mechanic", name));
        format!("{icon} **{name}** : {about}")
    }

    fn perk_line(&self, perk: Perk) -> String {
        let (icon, name) = (self.icon("star"), perk.name());
        let (name, about) = (self.named("perk", name), self.about("perk", name));
        format!("{icon} **{name}** — {about}")
    }

    fn event_about(&self, event: EventId, level: i32) -> String {
        if event == EventId::Blacksmith {
            let price = prices::blacksmith(level);
            return self.told("tower_event_blacksmith_desc", &[("price", &price)]);
        }
        self.about("event", event.name())
    }

    fn slot(&self, slot: Slot) -> String {
        let text = match slot {
            Slot::Weapon => "tower_slot_weapon",
            Slot::Armor => "tower_slot_armor",
            Slot::Relic => "tower_slot_relic",
        };
        self.told(text, &[])
    }

    /// The catalogue only knows the French name.
    fn blessing(&self, id: &str) -> String {
        match blessing(id) {
            Some(_) => self.named("blessing", id),
            None => id.to_string(),
        }
    }

    /// The emoji of a foe, or the icon of what it is.
    fn foe_icon(&self, emoji: &str, rank: FoeRank) -> String {
        let usual = if rank == FoeRank::Boss {
            "rpgBoss"
        } else {
            "rpgFight"
        };
        self.icon_or(emoji, usual)
    }

    /// A trapped room, by its real name: for who already met it.
    fn trapped_room(&self, room: HiddenRoom) -> String {
        self.named("guide", room.name())
    }

    /// What a skill does in the Tower, on a short line.
    fn skill_about(&self, skill: &TowerSkill) -> String {
        let effect = &skill.effect;
        let mut parts = Vec::new();
        if effect.damage_multiplier > 0.0 {
            let times = effect.damage_multiplier;
            parts.push(self.told("tower_skill_damage", &[("mult", &times)]));
        }
        let shares = [
            ("tower_skill_lifesteal", effect.lifesteal),
            ("tower_skill_heal", effect.heal_percent),
            ("tower_skill_pierce", effect.armor_piercing),
        ];
        for (text, share) in shares {
            if let Some(share) = share.filter(|share| *share != 0.0) {
                parts.push(self.told(text, &[("percent", &rounded(share * 100.0))]));
            }
        }
        if let Some(times) = effect.defense_multiplier.filter(|times| *times != 0.0) {
            parts.push(self.told("tower_skill_defense", &[("mult", &times)]));
        }
        if effect.evade_next_attack == Some(true) {
            parts.push(self.told("tower_skill_evade", &[]));
        }
        let turns = skill.cooldown_turns;
        parts.push(self.told("tower_skill_cooldown", &[("turns", &turns)]));
        parts.join(" · ")
    }
}

impl TowerNames for Seat<'_> {}
