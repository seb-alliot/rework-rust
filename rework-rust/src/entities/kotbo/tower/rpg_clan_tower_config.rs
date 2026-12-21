use runique::prelude::*;

// Réglages de la Tour de clan : une tour à part, ouverte chaque semaine, que les clans du
// serveur (rôles Discord, jamais les guildes RPG) gravissent chacun de leur côté.
//
// Tout le monde y entre à égalité, comme dans l'ascension du jour, et rien n'en sort : ni
// éclats, ni équipement, ni record. Seuls les étages conquis par le clan comptent.
model! {
    RpgClanTowerConfig,
    table: "rpg_clan_tower_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        enabled: bool [default: false],
        name: text [default: "Tour de clan"],

        // Étages dessinés, au même format que ceux de la Tour (voir `rpgTowerMap.ts`).
        layouts: json_binary [default: "[]"],
        // Dernier enregistrement des étages (voir `RpgTowerConfig.floorsUpdatedAt`).
        floors_updated_at: timestamp [auto_now],
        // Après le dernier étage dessiné : GENERATE (étages générés) ou LOOP (retour au premier).
        floors_after: text [default: "GENERATE"],
        generated_fog: bool [default: true],

        // Ouverture hebdomadaire, sur le fuseau du serveur : 0 = dimanche, 6 = samedi.
        weekday: int [default: 6],
        hour: int [default: 18],
        duration_hours: int [default: 48],

        // Points de clan (source RPG_TOWER_CLAN) par étage conquis, au membre qui l'a conquis.
        points_per_floor: int [default: 10],
        // Bonus du podium, versés au clan entier à la clôture : 1er, 2e, 3e.
        podium_points: array(i32) [nullable, default: [150, 100, 50]],
        // Paliers collectifs : étages gravis au total par les membres d'un clan pendant la semaine.
        // Chacun renforce les tentatives suivantes du clan (voir `CLAN_TOWER_MILESTONE_BONUSES`).
        milestones: array(i32) [nullable, default: [10, 25, 50]],

        // Salon où annoncer l'ouverture. `null` : aucune annonce.
        announce_channel_id: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_clan_tower_configs_guildId_fkey",
    },
}
