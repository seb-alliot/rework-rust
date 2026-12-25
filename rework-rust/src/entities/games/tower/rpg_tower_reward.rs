use runique::prelude::*;

// Récompense de la Tour versée au profil RPG : article de boutique payé en éclats, ou
// palier atteint. Le titre est désigné sans clé étrangère : un titre supprimé laisse une
// récompense inerte plutôt qu'une suppression en cascade silencieuse.
model! {
    RpgTowerReward,
    table: "rpg_tower_rewards",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // SHOP | MILESTONE
        kind: text [required],
        name: text [required],
        description: text [default: ""],
        emoji: text [default: ""],
        // Prix en éclats (SHOP).
        price: int [default: 0],
        // Étage à atteindre (MILESTONE).
        floor: int [default: 0],
        // Un article non répétable ne s'achète qu'une fois par joueur.
        repeatable: bool [default: false],

        title_id: text [nullable],
        role_id: text [nullable],
        coins: int [default: 0],
        // XP du RPG (`RpgProfile.xp`), jamais celle du module de niveaux du serveur.
        xp: int [default: 0],
        // Points de clan, ou XP de guilde RPG selon le mode d'équipe du serveur.
        clan_points: int [default: 0],
        // Objet du catalogue désigné par son nom, comme les butins.
        item_name: text [nullable],
        // Éclats versés par un palier.
        shards: int [default: 0],
        // Statistiques du profil RPG : POINTS (à répartir), ATTACK, DEFENSE, SPEED, HEALTH, ou
        // RANDOM (une de ces quatre, tirée à chaque versement). `statAmount` compte des points :
        // un point vaut +1 en attaque, défense ou vitesse, ou les PV d'un point de vitalité.
        stat: text [nullable],
        stat_amount: int [default: 0],
        // Énergie max ajoutée au profil RPG (et rendue d'autant).
        max_energy: int [default: 0],
        // Bons de reconversion donnés au profil RPG (un changement de classe gratuit chacun).
        reclass_vouchers: int [default: 0],
        // Achats au plus par joueur d'un article répétable ; 0 : sans limite.
        max_purchases: int [default: 0],
        // Remise à zéro de cette limite : NEVER, DAILY (minuit du serveur) ou WEEKLY (lundi).
        limit_period: text [default: "NEVER"],

        enabled: bool [default: true],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_tower_rewards_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, kind) as "rpg_tower_rewards_guildId_kind_idx",
        ],
    },
}
