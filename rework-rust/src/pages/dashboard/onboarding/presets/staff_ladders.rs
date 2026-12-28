//! The hierarchies of the staff the bot can make: a new server has none to pick from.
use runique::prelude::serde_json::{Value, json};

use crate::server_language::ServerLanguage;

/// A role to make, and what explains it.
#[derive(Clone, Copy)]
pub struct Rung {
    /// What the bot remembers it by: asked again, it takes the role instead of making
    /// another.
    pub key: &'static str,
    name: &'static str,
    pub color: &'static str,
    /// What it may do on Discord, among the powers the bot knows.
    power: &'static str,
    /// Whether its members are listed apart.
    hoist: bool,
    /// The text of what it does.
    pub duty: &'static str,
}

pub struct Structure {
    /// Its texts are `obl_<key>`, `obl_<key>_pitch` and `obl_<key>_detail`.
    pub key: &'static str,
    pub icon: &'static str,
    /// Above who leads something.
    pub top: &'static [Rung],
    /// Below.
    pub ground: &'static [Rung],
}

const FOUNDER: Rung = Rung {
    key: "staff.founder",
    name: "bot_role_founder",
    color: "#F59E0B",
    power: "admin",
    hoist: true,
    duty: "obl_duty_owner",
};
const ADMIN: Rung = Rung {
    key: "staff.admin",
    name: "bot_role_admin",
    color: "#EF4444",
    power: "admin",
    hoist: true,
    duty: "obl_duty_admin",
};
/// The owner's, without a founder.
const FIRST_ADMIN: Rung = Rung {
    duty: "obl_duty_owner",
    ..ADMIN
};
const STAFF_LEAD: Rung = Rung {
    key: "staff.supermod",
    name: "bot_role_staff_lead",
    color: "#F97316",
    power: "manage",
    hoist: true,
    duty: "obl_duty_staff_lead",
};
const MODERATOR: Rung = Rung {
    key: "staff.moderator",
    name: "bot_role_moderator",
    color: "#3B82F6",
    power: "moderate",
    hoist: true,
    duty: "obl_duty_mod",
};
const HELPER: Rung = Rung {
    key: "staff.helper",
    name: "bot_role_helper",
    color: "#10B981",
    power: "assist",
    hoist: true,
    duty: "obl_duty_helper",
};

pub static STRUCTURES: [Structure; 3] = [
    Structure {
        key: "founder",
        icon: "crown",
        top: &[FOUNDER, ADMIN],
        ground: &[MODERATOR, HELPER],
    },
    Structure {
        key: "admin",
        icon: "shield",
        top: &[FIRST_ADMIN, STAFF_LEAD],
        ground: &[MODERATOR, HELPER],
    },
    Structure {
        key: "flat",
        icon: "users",
        top: &[FIRST_ADMIN],
        ground: &[MODERATOR],
    },
];

/// Who leads what, whatever the structure: above the moderators so that their decisions
/// count, below the administrators who settle them.
pub static POLES: [Rung; 5] = [
    Rung {
        key: "staff.pole.moderation",
        name: "bot_role_pole_moderation",
        color: "#6366F1",
        power: "moderate",
        hoist: false,
        duty: "obl_duty_mod_lead",
    },
    Rung {
        key: "staff.pole.events",
        name: "bot_role_pole_events",
        color: "#EC4899",
        power: "coordinate",
        hoist: false,
        duty: "obl_duty_events",
    },
    Rung {
        key: "staff.pole.communication",
        name: "bot_role_pole_comms",
        color: "#0EA5E9",
        power: "coordinate",
        hoist: false,
        duty: "obl_duty_comms",
    },
    Rung {
        key: "staff.pole.recruitment",
        name: "bot_role_pole_recruit",
        color: "#8B5CF6",
        power: "coordinate",
        hoist: false,
        duty: "obl_duty_recruit",
    },
    Rung {
        key: "staff.pole.animation",
        name: "bot_role_pole_host",
        color: "#F59E0B",
        power: "coordinate",
        hoist: false,
        duty: "obl_duty_host",
    },
];

/// Those ticked at first.
pub const USUAL_POLES: [&str; 2] = ["staff.pole.moderation", "staff.pole.events"];

impl Rung {
    pub fn name(&self, language: ServerLanguage) -> String {
        language.text(self.name)
    }

    /// As the bot takes it.
    fn asked(&self, language: ServerLanguage) -> Value {
        json!({
            "key": self.key,
            "name": self.name(language),
            "color": self.color,
            "hoist": self.hoist,
            "power": self.power,
        })
    }
}

impl Structure {
    /// All it may hold, the highest first.
    pub fn rungs(&self) -> impl Iterator<Item = &'static Rung> {
        self.top.iter().chain(&POLES).chain(self.ground)
    }
}

/// The roles to ask of the bot, the highest first: it makes them in that order, which
/// decides of the hierarchy. The first structure stands for one that isn't known.
pub fn ladder(structure: &str, poles: &[String], language: ServerLanguage) -> Vec<Value> {
    let named = STRUCTURES.iter().find(|known| known.key == structure);
    named
        .unwrap_or(&STRUCTURES[0])
        .rungs()
        .filter(|rung| !is_pole(rung) || poles.iter().any(|key| key == rung.key))
        .map(|rung| rung.asked(language))
        .collect()
}

pub fn is_pole(rung: &Rung) -> bool {
    POLES.iter().any(|pole| pole.key == rung.key)
}
