//! What a floor, a room or a creature may be, by the names the database and
//! the bot know them under.
use serde::{Deserialize, Serialize};

/// An enum written under the given names, with the list of its choices.
macro_rules! choices {
    ($(#[$about:meta])* $name:ident { $($(#[$one:meta])* $choice:ident = $text:literal,)+ }) => {
        $(#[$about])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
        pub enum $name { $($(#[$one])* $choice,)+ }

        impl $name {
            pub const ALL: [Self; [$($text),+].len()] = [$(Self::$choice),+];

            pub const fn name(self) -> &'static str {
                match self { $(Self::$choice => $text,)+ }
            }
        }
    };
}

choices! {
    RoomKind {
        Start = "START",
        /// The player falls into one of the wells, at random.
        Well = "WELL",
        /// The player chooses between the entrances.
        Entrance = "ENTRANCE",
        Monster = "MONSTER",
        Elite = "ELITE",
        /// Looks like a corridor.
        Ambush = "AMBUSH",
        /// Where a wandering monster starts from.
        Wanderer = "WANDERER",
        Prisoner = "PRISONER",
        Boss = "BOSS",
        /// Opened by the keys of the floor.
        Stairs = "STAIRS",
        Exit = "EXIT",
        /// Falls after some steps: a guardian then holds the way.
        Collapse = "COLLAPSE",
        Toll = "TOLL",
        Trial = "TRIAL",
        /// Opened by the seals of the floor.
        Gate = "GATE",
        Seal = "SEAL",
        Chest = "CHEST",
        /// A chest that bites.
        Mimic = "MIMIC",
        Campfire = "CAMPFIRE",
        Merchant = "MERCHANT",
        Mercenary = "MERCENARY",
        Mentor = "MENTOR",
        Oracle = "ORACLE",
        Fountain = "FOUNTAIN",
        Shrine = "SHRINE",
        Event = "EVENT",
        Trap = "TRAP",
        /// Two rooms linked wherever they stand.
        WarpA = "WARP_A",
        WarpB = "WARP_B",
        Empty = "EMPTY",
    }
}

impl RoomKind {
    /// What closes a floor: each one has exactly one.
    pub const fn is_exit(self) -> bool {
        use RoomKind::*;
        matches!(self, Boss | Stairs | Gate | Exit | Collapse | Toll)
    }

    pub const fn is_entry(self) -> bool {
        matches!(self, Self::Start | Self::Well | Self::Entrance)
    }

    /// The rooms that may hold a key of the sealed stairs.
    pub const fn may_hold_key(self) -> bool {
        matches!(self, Self::Elite | Self::Chest | Self::Trial)
    }

    /// The rooms a clan conquers by clearing them: those with an opponent.
    pub const fn is_conquerable(self) -> bool {
        use RoomKind::*;
        matches!(self, Elite | Trial | Seal | Prisoner) || self.is_exit()
    }

    /// The other end of a portal.
    pub const fn twin(self) -> Option<Self> {
        match self {
            Self::WarpA => Some(Self::WarpB),
            Self::WarpB => Some(Self::WarpA),
            _ => None,
        }
    }
}

choices! {
    ChestKind { Both = "BOTH", Gold = "GOLD", Gear = "GEAR", }
}

choices! {
    OfferKind { Potion = "POTION", Heal = "HEAL", Gear = "GEAR", }
}

choices! {
    /// What a freed prisoner gives.
    CaptiveKind { Random = "RANDOM", Gold = "GOLD", Potion = "POTION", Ally = "ALLY", }
}

choices! {
    /// Seen before the fight, and calls for an answer.
    Trait {
        Armored = "ARMORED",
        /// Takes back a share of the damage it does.
        Vampiric = "VAMPIRIC",
        /// May dodge.
        Swift = "SWIFT",
        /// Sends back a share of the damage.
        Thorny = "THORNY",
        Berserk = "BERSERK",
        Regenerating = "REGENERATING",
    }
}

choices! {
    /// What a guardian does besides its heavy blows and its rage.
    Mechanic { Shield = "SHIELD", Summoner = "SUMMONER", Phases = "PHASES", }
}

choices! {
    /// What the room of a guardian asks for.
    MechanicChoice {
        Random = "RANDOM",
        None = "NONE",
        Shield = "SHIELD",
        Summoner = "SUMMONER",
        Phases = "PHASES",
    }
}

choices! {
    /// A story with two choices: the second one never risks anything.
    EventId {
        BloodAltar = "BLOOD_ALTAR",
        Gambler = "GAMBLER",
        Spring = "SPRING",
        Blacksmith = "BLACKSMITH",
        CursedPact = "CURSED_PACT",
    }
}

choices! {
    EventChoice {
        Random = "RANDOM",
        BloodAltar = "BLOOD_ALTAR",
        Gambler = "GAMBLER",
        Spring = "SPRING",
        Blacksmith = "BLACKSMITH",
        CursedPact = "CURSED_PACT",
    }
}

impl EventChoice {
    /// The event asked for, `None` to draw one.
    pub const fn imposed(self) -> Option<EventId> {
        match self {
            Self::Random => None,
            Self::BloodAltar => Some(EventId::BloodAltar),
            Self::Gambler => Some(EventId::Gambler),
            Self::Spring => Some(EventId::Spring),
            Self::Blacksmith => Some(EventId::Blacksmith),
            Self::CursedPact => Some(EventId::CursedPact),
        }
    }
}

choices! {
    /// The mood of a floor: it changes how the floor is crossed.
    Mood {
        None = "NONE",
        /// The player is slowed down.
        Flooded = "FLOODED",
        /// A fire spreads from room to room.
        Burning = "BURNING",
        /// What heals gives back more.
        Blessed = "BLESSED",
        /// Hides the floor for a while, with richer chests.
        Mist = "MIST",
        /// Softens the first blow of each side.
        Frost = "FROST",
        /// Wandering monsters go twice as fast, ambushes pay more.
        Moonless = "MOONLESS",
    }
}

choices! {
    /// What a floor looks like, without any effect on the game.
    Theme {
        /// Follows the height.
        Auto = "AUTO",
        Stone = "STONE",
        Moss = "MOSS",
        Crypt = "CRYPT",
        Ice = "ICE",
        Forge = "FORGE",
        Arcane = "ARCANE",
        Abyss = "ABYSS",
    }
}

choices! {
    /// After the last drawn floor.
    FloorsAfter { Generate = "GENERATE", Loop = "LOOP", }
}

choices! {
    /// A curse the player chooses at the start, for more shards.
    Heat {
        /// Stronger monsters.
        Ferocious = "FEROCIOUS",
        /// Heals give back half.
        Famine = "FAMINE",
        /// Dearer merchants.
        Greed = "GREED",
        /// No potion at the start.
        Dry = "DRY",
    }
}

impl Heat {
    /// The curses of a mask: its first bit is the first of them.
    pub fn of_mask(mask: i32) -> Vec<Self> {
        let all = (0..).zip(Self::ALL);
        all.filter(|(place, _): &(u32, _)| mask & (1 << place) != 0)
            .map(|(_, heat)| heat)
            .collect()
    }
}

choices! {
    /// How strong an opponent is, and what beating it brings.
    FoeRank { Combat = "COMBAT", Elite = "ELITE", Boss = "BOSS", }
}

choices! {
    Rarity {
        Common = "COMMON",
        Uncommon = "UNCOMMON",
        Rare = "RARE",
        Epic = "EPIC",
        Legendary = "LEGENDARY",
    }
}

choices! {
    /// What only a relic does, beyond its numbers.
    Perk {
        FirstStrike = "FIRST_STRIKE",
        LastStand = "LAST_STAND",
        Execute = "EXECUTE",
        GuardianPotion = "GUARDIAN_POTION",
        ShardSeeker = "SHARD_SEEKER",
    }
}
