use runique::prelude::*;

// Profil Tour d'un joueur, séparé du profil RPG.
model! {
    RpgTowerProfile,
    table: "rpg_tower_profiles",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],

        shards: int [default: 0],
        lifetime_shards: int [default: 0],
        // Meilleur étage de la saison en cours.
        best_floor: int [default: 0],
        best_floor_at: timestamp [nullable],
        // Salles explorées lors du record de la saison : départage les égalités d'étages.
        best_rooms: int [default: 0],
        best_floor_all_time: int [default: 0],
        total_runs: int [default: 0],

        week_shards: int [default: 0],
        week_start: timestamp [nullable],
        // Défi du jour : jours joués d'affilée, et le dernier joué (clé du jour).
        daily_streak: int [default: 0],
        daily_last_key: text [nullable],

        // Améliorations permanentes valables dans la Tour seulement : { potion: 1, vigor: 2 }.
        upgrades: json_binary [default: "{}"],
        // Paliers déjà versés et articles uniques déjà achetés.
        claimed_reward_ids: array(text) [nullable, default: []],
        // Achats de la boutique par article : { rewardId: { count: 3, key: "2026-09-30" } }, la clé
        // désignant la période du compteur. Borne les articles à quantité limitée.
        purchases: json_binary [default: "{}"],
        // Salles piégées déjà rencontrées (MIMIC, AMBUSH, WANDERER) : le guide ne les dévoile
        // qu'au joueur qui est tombé dessus.
        discovered_rooms: array(text) [nullable, default: []],
        // Bilan d'une partie close en l'absence du joueur, affiché une fois à son retour.
        pending_settlement: json_binary [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_tower_profiles_guildId_fkey",
        has_many: RpgTowerRun via profile_id as runs,
    },
    meta: {
        unique_together: [
            (guild_id, user_id) as "rpg_tower_profiles_guildId_userId_key",
        ],
        indexes: [
            (guild_id, best_floor) as "rpg_tower_profiles_guildId_bestFloor_idx",
        ],
    },
}
