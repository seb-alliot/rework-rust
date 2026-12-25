//! The achievements and their icons.
use super::{Achievement, Label};

const KOTBO: &str = "M6 0L18 0A6 6 0 0 1 24 6L24 18A6 6 0 0 1 18 24L6 24A6 6 0 0 1 0 18L0 6A6 6 0 0 1 6 0ZM7.8 6A1.05 1.05 0 0 1 8.85 7.05L8.85 16.95A1.05 1.05 0 0 1 7.8 18A1.05 1.05 0 0 1 6.75 16.95L6.75 7.05A1.05 1.05 0 0 1 7.8 6ZM8.85 9.75C11.25 9.75 15 7.5 15 7.5C15 7.5 15.75 9 13.5 11.25C12 12.75 8.85 13.5 8.85 13.5ZM8.85 14.25C11.25 14.25 15.75 16.5 15.75 16.5C15.75 16.5 15 18.75 12.75 18C11.25 17.25 8.85 15.75 8.85 15.75ZM16.2 12A1.05 1.05 0 1 0 18.3 12A1.05 1.05 0 1 0 16.2 12Z";

const GEM: &str = "M6 3h12l4 6-10 12L2 9l4-6z";

const GIFT: &str = "M3 8h8v4H3zM13 8h8v4h-8zM4 13h7v8H4zM13 13h7v8h-7zM12 7.5C10 3 6 4 7.5 6.5 8.3 7.8 10.5 8 12 8c1.5 0 3.7-.2 4.5-1.5C18 4 14 3 12 7.5z";

const REFERRAL: &str =
    "M9 3a4 4 0 1 0 0 8a4 4 0 1 0 0-8zM1 21a8 8 0 0 1 16 0zM19 7h2v3h3v2h-3v3h-2v-3h-3v-2h3z";

const BOLT: &str = "M13 2L4 14h7l-1 8 9-12h-7l1-8z";

const SHIELD: &str = "M12 2l8 3v6c0 5.5-3.4 9.7-8 11-4.6-1.3-8-5.5-8-11V5l8-3z";

const PEAK: &str = "M2 20L9 7l4 6 3-4 6 11H2z";

const TROPHY: &str = "M7 3h10v6a5 5 0 0 1-10 0V3zM17 4h4v3c0 2.4-1.8 4.3-4.2 4.5l.2-2c1.3-.3 2-1.2 2-2.5V6h-2zM7 4H3v3c0 2.4 1.8 4.3 4.2 4.5l-.2-2C5.7 9.2 5 8.3 5 7V6h2zM11 14h2v4h-2zM7 19h10v3H7z";

const HEART: &str = "M12 21l-1.5-1.4C5.4 15 2 11.9 2 8.1 2 5 4.4 2.6 7.5 2.6c1.7 0 3.4.8 4.5 2.1 1.1-1.3 2.8-2.1 4.5-2.1C19.6 2.6 22 5 22 8.1c0 3.8-3.4 6.9-8.5 11.5L12 21z";

const STAR: &str = "M12 2.5l2.53 6.52 6.98.39-5.42 4.42 1.79 6.76L12 16.8l-5.88 3.79 1.79-6.76-5.42-4.42 6.98-.39L12 2.5z";

const TARGET: &str = "M12 2a10 10 0 1 0 0 20 10 10 0 1 0 0-20zm0 3a7 7 0 1 1 0 14 7 7 0 1 1 0-14zm0 3a4 4 0 1 0 0 8 4 4 0 1 0 0-8z";

const BUG: &str = "M12 8a5 6 0 1 0 0 12a5 6 0 1 0 0-12zM11.4 9.5h1.2v9h-1.2zM12 3a2.5 2.5 0 1 0 0 5a2.5 2.5 0 1 0 0-5zM2.5 10h4.8v1.4H2.5zM16.7 10h4.8v1.4h-4.8zM2 13.3h4.5v1.4H2zM17.5 13.3H22v1.4h-4.5zM2.5 17h4.8v1.4H2.5zM16.7 17h4.8v1.4h-4.8z";

const CODE: &str = "M7 6.2L1.4 12 7 17.8 8.4 16.4 4.2 12 8.4 7.6zM17 6.2L15.6 7.6 19.8 12 15.6 16.4 17 17.8 22.6 12zM13.1 4.5l1.8.5-4 14.5-1.8-.5z";

const FLASK: &str =
    "M9 2h6v1.6h-1v5.2l5.6 9.6A2.4 2.4 0 0 1 17.5 22h-11a2.4 2.4 0 0 1-2.1-3.6L10 8.8V3.6H9z";

pub const ACHIEVEMENTS: &[Achievement] = &[
    Achievement {
        id: "kotbo_staff",
        label: Label {
            fr: "Staff Kotbo",
            en: "Kotbo Staff",
        },
        description: Label {
            fr: "Faire partie de l'équipe d'administration de Kotbo.",
            en: "Be part of the Kotbo administration team.",
        },
        title: Label {
            fr: "Staff Kotbo",
            en: "Kotbo Staff",
        },
        tier: "kotbo",
        icon: KOTBO,
        image: Some("kotbo"),
        metric: "staff",
        threshold: 1.0,
        revocable: true,
    },
    Achievement {
        id: "supporter_1",
        label: Label {
            fr: "Soutien",
            en: "Supporter",
        },
        description: Label {
            fr: "Payer un abonnement Kotbo depuis 1 mois.",
            en: "Pay for a Kotbo subscription for 1 month.",
        },
        title: Label {
            fr: "Soutien",
            en: "Supporter",
        },
        tier: "bronze",
        icon: GEM,
        image: None,
        metric: "supporterMonths",
        threshold: 1.0,
        revocable: false,
    },
    Achievement {
        id: "supporter_6",
        label: Label {
            fr: "Mécène",
            en: "Patron",
        },
        description: Label {
            fr: "Payer un abonnement Kotbo depuis 6 mois.",
            en: "Pay for a Kotbo subscription for 6 months.",
        },
        title: Label {
            fr: "Mécène",
            en: "Patron",
        },
        tier: "silver",
        icon: GEM,
        image: None,
        metric: "supporterMonths",
        threshold: 6.0,
        revocable: false,
    },
    Achievement {
        id: "supporter_12",
        label: Label {
            fr: "Grand mécène",
            en: "Grand patron",
        },
        description: Label {
            fr: "Payer un abonnement Kotbo depuis 12 mois.",
            en: "Pay for a Kotbo subscription for 12 months.",
        },
        title: Label {
            fr: "Grand mécène",
            en: "Grand patron",
        },
        tier: "gold",
        icon: GEM,
        image: None,
        metric: "supporterMonths",
        threshold: 12.0,
        revocable: false,
    },
    Achievement {
        id: "gift_giver",
        label: Label {
            fr: "Bienfaiteur",
            en: "Benefactor",
        },
        description: Label {
            fr: "Offrir Kotbo à un serveur.",
            en: "Gift Kotbo to a server.",
        },
        title: Label {
            fr: "Bienfaiteur",
            en: "Benefactor",
        },
        tier: "gold",
        icon: GIFT,
        image: None,
        metric: "giftsOffered",
        threshold: 1.0,
        revocable: false,
    },
    Achievement {
        id: "referrer",
        label: Label {
            fr: "Parrain",
            en: "Referrer",
        },
        description: Label {
            fr: "Parrainer un serveur qui a payé son abonnement Kotbo.",
            en: "Refer a server that paid for its Kotbo subscription.",
        },
        title: Label {
            fr: "Parrain",
            en: "Referrer",
        },
        tier: "silver",
        icon: REFERRAL,
        image: None,
        metric: "referrals",
        threshold: 1.0,
        revocable: false,
    },
    Achievement {
        id: "level_25",
        label: Label {
            fr: "Habitué",
            en: "Regular",
        },
        description: Label {
            fr: "Atteindre le niveau 25 sur un serveur.",
            en: "Reach level 25 on a server.",
        },
        title: Label {
            fr: "Habitué",
            en: "Regular",
        },
        tier: "bronze",
        icon: BOLT,
        image: None,
        metric: "maxLevel",
        threshold: 25.0,
        revocable: false,
    },
    Achievement {
        id: "level_50",
        label: Label {
            fr: "Vétéran",
            en: "Veteran",
        },
        description: Label {
            fr: "Atteindre le niveau 50 sur un serveur.",
            en: "Reach level 50 on a server.",
        },
        title: Label {
            fr: "Vétéran",
            en: "Veteran",
        },
        tier: "silver",
        icon: SHIELD,
        image: None,
        metric: "maxLevel",
        threshold: 50.0,
        revocable: false,
    },
    Achievement {
        id: "level_100",
        label: Label {
            fr: "Légende",
            en: "Legend",
        },
        description: Label {
            fr: "Atteindre le niveau 100 sur un serveur.",
            en: "Reach level 100 on a server.",
        },
        title: Label {
            fr: "Légende",
            en: "Legend",
        },
        tier: "gold",
        icon: PEAK,
        image: None,
        metric: "maxLevel",
        threshold: 100.0,
        revocable: false,
    },
    Achievement {
        id: "first_place",
        label: Label {
            fr: "Numéro un",
            en: "Number one",
        },
        description: Label {
            fr: "Être premier du classement d'XP d'un serveur d'au moins 10 membres.",
            en: "Top the XP leaderboard of a server with at least 10 members.",
        },
        title: Label {
            fr: "Numéro un",
            en: "Number one",
        },
        tier: "gold",
        icon: TROPHY,
        image: None,
        metric: "firstPlaces",
        threshold: 1.0,
        revocable: false,
    },
    Achievement {
        id: "reputation_50",
        label: Label {
            fr: "Apprécié",
            en: "Appreciated",
        },
        description: Label {
            fr: "Recevoir 50 points de réputation.",
            en: "Receive 50 reputation points.",
        },
        title: Label {
            fr: "Apprécié",
            en: "Appreciated",
        },
        tier: "silver",
        icon: HEART,
        image: None,
        metric: "reputation",
        threshold: 50.0,
        revocable: false,
    },
    Achievement {
        id: "starboard_10",
        label: Label {
            fr: "Étoile",
            en: "Star",
        },
        description: Label {
            fr: "Voir 10 de ses messages mis en avant sur un starboard.",
            en: "Get 10 of your messages featured on a starboard.",
        },
        title: Label {
            fr: "Étoile",
            en: "Star",
        },
        tier: "silver",
        icon: STAR,
        image: None,
        metric: "starboard",
        threshold: 10.0,
        revocable: false,
    },
    Achievement {
        id: "quests_50",
        label: Label {
            fr: "Aventurier",
            en: "Adventurer",
        },
        description: Label {
            fr: "Terminer 50 quêtes.",
            en: "Complete 50 quests.",
        },
        title: Label {
            fr: "Aventurier",
            en: "Adventurer",
        },
        tier: "bronze",
        icon: TARGET,
        image: None,
        metric: "questsClaimed",
        threshold: 50.0,
        revocable: false,
    },
    Achievement {
        id: "bug_hunter",
        label: Label {
            fr: "Chercheur de bug",
            en: "Bug hunter",
        },
        description: Label {
            fr: "Signaler un bug confirmé par l'équipe Kotbo.",
            en: "Report a bug confirmed by the Kotbo team.",
        },
        title: Label {
            fr: "Chercheur de bug",
            en: "Bug hunter",
        },
        tier: "silver",
        icon: BUG,
        image: None,
        metric: "manual",
        threshold: 1.0,
        revocable: false,
    },
    Achievement {
        id: "tester",
        label: Label {
            fr: "Testeur",
            en: "Tester",
        },
        description: Label {
            fr: "Aider l'équipe Kotbo à tester les nouveautés.",
            en: "Help the Kotbo team test new features.",
        },
        title: Label {
            fr: "Testeur",
            en: "Tester",
        },
        tier: "silver",
        icon: FLASK,
        image: None,
        metric: "manual",
        threshold: 1.0,
        revocable: false,
    },
    Achievement {
        id: "contributor",
        label: Label {
            fr: "Contributeur",
            en: "Contributor",
        },
        description: Label {
            fr: "Contribuer au code de Kotbo.",
            en: "Contribute to Kotbo's code.",
        },
        title: Label {
            fr: "Contributeur",
            en: "Contributor",
        },
        tier: "gold",
        icon: CODE,
        image: None,
        metric: "manual",
        threshold: 1.0,
        revocable: false,
    },
];
