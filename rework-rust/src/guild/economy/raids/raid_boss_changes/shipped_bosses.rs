//! The bosses Kotbo comes with.

/// A boss the game ships with.
pub struct Shipped {
    pub name: &'static str,
    pub description: &'static str,
    pub emoji: &'static str,
    pub level: i32,
    pub attack: i32,
    pub defense: i32,
    pub speed: i32,
    pub spells: &'static [&'static str],
}

pub const SHIPPED: [Shipped; 4] = [
    Shipped {
        name: "Colosse de Rouille",
        description: "Une carcasse de siège que personne n'a fini de démonter. Elle encaisse plus qu'elle ne frappe.",
        emoji: "🗿",
        level: 15,
        attack: 52,
        defense: 48,
        speed: 8,
        spells: &["stone_carapace", "crushing_blow"],
    },
    Shipped {
        name: "Hydre Ancestrale",
        description: "Chaque tête recousue rend la suivante plus affamée. La laisser respirer, c'est tout recommencer.",
        emoji: "🐍",
        level: 20,
        attack: 68,
        defense: 30,
        speed: 18,
        spells: &["devouring_maw", "armor_breaker", "frenzy"],
    },
    Shipped {
        name: "Seigneur des Cendres",
        description: "Il ne défend rien. Il attend simplement que vous frappiez assez longtemps pour brûler.",
        emoji: "🔥",
        level: 25,
        attack: 84,
        defense: 38,
        speed: 22,
        spells: &["burning_scales", "terrifying_roar", "last_breath"],
    },
    Shipped {
        name: "Dévoreur d'Étoiles",
        description: "Ce qui reste quand une constellation a fini d'être digérée. Le raid des serveurs qui ont tout vu.",
        emoji: "🌌",
        level: 30,
        attack: 104,
        defense: 56,
        speed: 26,
        spells: &[
            "armor_breaker",
            "stone_carapace",
            "devouring_maw",
            "last_breath",
        ],
    },
];
