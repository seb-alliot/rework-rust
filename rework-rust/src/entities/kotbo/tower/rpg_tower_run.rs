use runique::prelude::*;

// Ascension en cours ou terminée. Tout l'état jetable (stats, équipement, bénédictions,
// combat) vit dans `state` et disparaît avec la partie.
model! {
    RpgTowerRun,
    table: "rpg_tower_runs",
    columns: camelCase,
    pk: id => Pk,
    {
        profile_id: Pk [required],
        guild_id: text [required],
        user_id: text [required],

        // ACTIVE | DEAD | LEFT
        status: text [default: "ACTIVE"],
        floor: int [default: 1],
        // Incrémenté à chaque action : un vieux bouton ou un double clic ne rejoue rien.
        version: int [default: 0],
        state: json_binary [required],

        shards_earned: int [default: 0],

        // CLASSIC | DAILY | CLAN. L'ascension du jour a son propre classement ; celle de la Tour de
        // clan compte pour son clan (voir `RpgClanTowerEvent`).
        mode: text [default: "CLASSIC"],
        // Jour de l'ascension du jour (« 2026-09-28 », UTC), ou tentative de la Tour de clan
        // (« clan:<événement>:<jour> »).
        daily_key: text [nullable],
        // Tour de clan : l'événement et le clan du joueur à son entrée.
        clan_event_id: text [nullable],
        clan_id: text [nullable],
        // Bilan écrit à la clôture, pour les classements et les statistiques du dashboard.
        floors_cleared: int [default: 0],
        rooms_explored: int [default: 0],
        // Monstre qui a fait tomber le joueur.
        killed_by: text [nullable],
        // Salle de la mort et empreinte de son étage (voir `towerLayoutKey`) : la carte des morts du
        // dashboard ne compte que les morts d'un étage resté tel quel depuis.
        death_room: text [nullable],
        death_floor_key: text [nullable],
        // Empreinte de la carte de chaque étage atteint, dans l'ordre : les statistiques par carte
        // du dashboard. Vide pour les parties d'avant ce champ.
        floor_keys: array(text) [nullable, default: []],
        // Fantôme : la meilleure pièce portée à la mort, que le premier joueur à vaincre la même
        // salle récupère. `ghostClaimedBy` : qui l'a prise.
        ghost_gear: json_binary [nullable],
        ghost_claimed_by: text [nullable],

        started_at: timestamp [auto_now],
        last_action_at: timestamp [auto_now],
        ended_at: timestamp [nullable],
    },
    relations: {
        belongs_to: RpgTowerProfile via profile_id [cascade, cascade] as "rpg_tower_runs_profileId_fkey",
    },
    meta: {
        indexes: [
            (profile_id, status) as "rpg_tower_runs_profileId_status_idx",
            (guild_id, user_id, status) as "rpg_tower_runs_guildId_userId_status_idx",
            (guild_id, mode, daily_key) as "rpg_tower_runs_guildId_mode_dailyKey_idx",
            (guild_id, death_floor_key) as "rpg_tower_runs_guildId_deathFloorKey_idx",
            (clan_event_id, user_id) as "rpg_tower_runs_clanEventId_userId_idx",
        ],
    },
}
