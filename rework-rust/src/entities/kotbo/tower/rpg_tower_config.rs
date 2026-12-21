use runique::prelude::*;

// Réglages de la Tour d'un serveur.
//
// La Tour a ses propres statistiques, son équipement et sa monnaie : rien de ce qu'on y
// trouve ne rejoint le profil RPG, sinon les récompenses de la boutique et des paliers.
model! {
    RpgTowerConfig,
    table: "rpg_tower_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        enabled: bool [default: false],
        name: text [default: "La Tour"],
        emoji: text [default: ""],
        description: text [default: ""],

        // COMPRESSED : les stats du RPG sont compressées (logarithme) puis plafonnées.
        // RESET : tout le monde part des stats de base, seul le titre porté compte.
        entry_mode: text [default: "COMPRESSED"],
        // Bonus maximal hérité des stats du RPG, en pourcentage des stats de base de la Tour.
        inherit_cap_percent: int [default: 50],
        // Bonus maximal accordé par le titre porté, en pourcentage des stats de base.
        title_cap_percent: int [default: 30],

        // Croissance de la force des monstres à chaque étage, en pourcentage.
        floor_growth_percent: int [default: 8],
        boss_every: int [default: 10],
        blessing_every: int [default: 5],
        max_blessings: int [default: 6],

        shards_per_floor: int [default: 10],
        // Éclats en plus pour chaque salle résolue, qui récompensent l'exploration. 0 : aucun.
        shards_per_room: int [default: 0],
        // Part des éclats conservée après une mort, en pourcentage.
        death_shard_percent: int [default: 50],
        // Part des éclats conservée en quittant la Tour hors palier sûr. Juste après un boss,
        // quitter garde tout.
        leave_shard_percent: int [default: 80],
        // Plafond d'éclats gagnés par semaine et par joueur. 0 = aucun plafond.
        weekly_shard_cap: int [default: 0],
        idle_timeout_minutes: int [default: 30],

        currency_name: text [default: "Éclats de Tour"],
        currency_emoji: text [default: ""],

        // Améliorations permanentes vendues contre des éclats (voir `TowerUpgradeDef`). `null` :
        // les améliorations par défaut.
        upgrades: json_binary [nullable],
        // Prix et soins du marchand (voir `TowerMerchantSettings`). `null` : réglages par défaut.
        merchant: json_binary [nullable],

        // Étages dessinés depuis le dashboard, dans l'ordre de la montée (voir `rpgTowerMap.ts`).
        // Tant que la carte n'est pas activée, la Tour tire ses portes au hasard.
        layout_enabled: bool [default: false],
        layouts: json_binary [default: "[]"],
        // Après le dernier étage dessiné : GENERATE (étages générés) ou LOOP (retour au premier).
        floors_after: text [default: "GENERATE"],
        // Brouillard de guerre sur les étages générés.
        generated_fog: bool [default: true],
        // Ancienne carte unique, d'avant les étages : relue comme premier étage si `layouts` est vide.
        layout: json_binary [nullable],
        // Dernier enregistrement des étages : le bot ne relit `layouts`, qui pèse des mégaoctets
        // sur une grande tour, que quand cette date a bougé.
        floors_updated_at: timestamp [auto_now],

        // Prix en éclats d'une compétence du RPG, achetée pour une seule ascension.
        skill_price: int [default: 10],
        // Réserve d'or de la source commune, remplie et bue par tous les joueurs du serveur.
        fountain_gold: int [default: 0],

        // Ascension du jour : même graine pour tous, stats égales, une tentative par jour.
        daily_enabled: bool [default: false],
        // Dernier jour (clé du jour, fuseau du serveur) dont le podium du défi a été payé.
        daily_paid_key: text [nullable],
        // Salon où annoncer les records de la saison. `null` : aucune annonce.
        announce_channel_id: text [nullable],

        // Début de la saison en cours : le classement se lit sur `RpgTowerProfile.bestFloor`,
        // remis à zéro à chaque nouvelle saison.
        season_started_at: timestamp [auto_now],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_tower_configs_guildId_fkey",
    },
}
