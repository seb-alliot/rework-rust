//! Where a player wears what they own (`rpgEquipment.ts`).
use entities_games::{
    economy_config::Model as Settings,
    rpg_profile::{Column, Model as Player},
};
use guild_rpg::characters::statistics::open_accessories;

/// The energy a player may win above that of the server.
pub const MOST_BONUS_ENERGY: i32 = 2_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Weapon,
    Armor,
    Accessory,
    Accessory2,
    Accessory3,
}

/// In the order they are shown in.
pub const SLOTS: [Slot; 5] = [
    Slot::Weapon,
    Slot::Armor,
    Slot::Accessory,
    Slot::Accessory2,
    Slot::Accessory3,
];

/// The weapon and the armor, open to everyone.
const ALWAYS_OPEN: usize = 2;

impl Slot {
    /// As the buttons name it.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Weapon => "weapon",
            Self::Armor => "armor",
            Self::Accessory => "accessory",
            Self::Accessory2 => "accessory2",
            Self::Accessory3 => "accessory3",
        }
    }

    pub fn named(key: &str) -> Option<Self> {
        SLOTS.into_iter().find(|slot| slot.key() == key)
    }

    pub const fn column(self) -> Column {
        match self {
            Self::Weapon => Column::WeaponId,
            Self::Armor => Column::ArmorId,
            Self::Accessory => Column::AccessoryId,
            Self::Accessory2 => Column::Accessory2Id,
            Self::Accessory3 => Column::Accessory3Id,
        }
    }

    /// The three slots of the accessories are named as one.
    pub const fn family(self) -> Self {
        match self {
            Self::Accessory2 | Self::Accessory3 => Self::Accessory,
            other => other,
        }
    }

    /// The family an item of this type (`WEAPON`…) goes in, `None` when it isn't worn.
    pub fn for_item(kind: &str) -> Option<Self> {
        match kind {
            "WEAPON" => Some(Self::Weapon),
            "ARMOR" => Some(Self::Armor),
            "ACCESSORY" => Some(Self::Accessory),
            _ => None,
        }
    }

    /// Those a player of this level may use.
    pub fn open_at(level: i32) -> impl Iterator<Item = Self> {
        SLOTS
            .into_iter()
            .take(ALWAYS_OPEN + open_accessories(level))
    }
}

/// What a player wears, and the energy they may hold.
pub trait Wears {
    fn worn_in(&self, slot: Slot) -> Option<&str>;
    fn level(&self) -> i32;
    fn bonus_energy(&self) -> i32;

    /// Where the item is worn.
    fn slot_of(&self, item_id: &str) -> Option<Slot> {
        SLOTS
            .into_iter()
            .find(|slot| self.worn_in(*slot) == Some(item_id))
    }

    /// All that is worn, each item once.
    fn worn_items(&self) -> Vec<&str> {
        let mut worn: Vec<&str> = Vec::with_capacity(SLOTS.len());
        for item_id in SLOTS.into_iter().filter_map(|slot| self.worn_in(slot)) {
            if !worn.contains(&item_id) {
                worn.push(item_id);
            }
        }
        worn
    }

    fn free_accessory(&self) -> Option<Slot> {
        Slot::open_at(self.level())
            .filter(|slot| slot.family() == Slot::Accessory)
            .find(|slot| self.worn_in(*slot).is_none())
    }

    fn most_energy(&self, settings: &Settings) -> i32 {
        let own = Ord::max(0, self.bonus_energy());
        settings.max_energy.saturating_add(own)
    }
}

impl Wears for Player {
    fn worn_in(&self, slot: Slot) -> Option<&str> {
        let worn = match slot {
            Slot::Weapon => &self.weapon_id,
            Slot::Armor => &self.armor_id,
            Slot::Accessory => &self.accessory_id,
            Slot::Accessory2 => &self.accessory2_id,
            Slot::Accessory3 => &self.accessory3_id,
        };
        worn.as_deref().filter(|item_id| !item_id.is_empty())
    }

    fn level(&self) -> i32 {
        self.level
    }

    fn bonus_energy(&self) -> i32 {
        self.bonus_max_energy
    }
}
