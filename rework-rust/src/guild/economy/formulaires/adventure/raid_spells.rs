//! The spells the game offers for the bosses of its raids.
use runique::prelude::serde_json::{Value, json};

/// The spells a boss may be given (`RAID_SPELLS` of `rpgRaidContent.ts`).
pub fn spell_choices() -> Value {
    json!([
        {
            "id": "crushing_blow",
            "name": "Frappe écrasante",
            "emoji": "💥",
            "icon": "AlertTriangle",
            "description": "Un coup massif à 190 % de dégâts.",
            "cooldownTurns": 3,
            "effect": { "damageMultiplier": 1.9 },
        },
        {
            "id": "armor_breaker",
            "name": "Brise-armure",
            "emoji": "🪓",
            "icon": "Unlock",
            "description": "Ignore 60 % de votre défense.",
            "cooldownTurns": 4,
            "effect": { "damageMultiplier": 1.4, "armorPiercing": 0.6 },
        },
        {
            "id": "devouring_maw",
            "name": "Gueule dévorante",
            "emoji": "🩸",
            "icon": "Heart",
            "description": "Rend au boss la moitié des dégâts infligés.",
            "cooldownTurns": 5,
            "effect": { "damageMultiplier": 1.2, "lifesteal": 0.5 },
        },
        {
            "id": "stone_carapace",
            "name": "Carapace de pierre",
            "emoji": "🪨",
            "icon": "Pillar",
            "description": "Le boss ne frappe pas et triple sa défense pendant deux tours.",
            "cooldownTurns": 5,
            "effect": { "damageMultiplier": 0, "defenseMultiplier": 3, "durationTurns": 2 },
        },
        {
            "id": "terrifying_roar",
            "name": "Rugissement terrifiant",
            "emoji": "📢",
            "icon": "Bell",
            "description": "Vous perdez votre tour suivant.",
            "cooldownTurns": 6,
            "effect": { "damageMultiplier": 0, "stunNextTurn": true },
        },
        {
            "id": "burning_scales",
            "name": "Écailles brûlantes",
            "emoji": "🔥",
            "icon": "Sun",
            "description": "Renvoie un quart des dégâts reçus pendant trois tours.",
            "cooldownTurns": 6,
            "effect": { "damageMultiplier": 0, "thorns": 0.25, "durationTurns": 3 },
        },
        {
            "id": "frenzy",
            "name": "Frénésie",
            "emoji": "😤",
            "icon": "Sparkles",
            "description": "À mi-réserve, le boss frappe plus fort et encaisse mieux pendant trois tours.",
            "cooldownTurns": 5,
            "triggerBelowHealth": 0.5,
            "effect": { "damageMultiplier": 1.5, "damageReduction": 0.3, "durationTurns": 3 },
        },
        {
            "id": "last_breath",
            "name": "Souffle d'agonie",
            "emoji": "☄️",
            "icon": "Ghost",
            "description": "Sous un quart de réserve, un souffle à 260 % de dégâts.",
            "cooldownTurns": 4,
            "triggerBelowHealth": 0.25,
            "effect": { "damageMultiplier": 2.6, "armorPiercing": 0.3 },
        },
    ])
}
