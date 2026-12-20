use runique::prelude::*;

// Partie de donjon d'un joueur. Le butin reste en attente ici tant que le joueur n'est pas
// sorti : une défaite le fait perdre en entier.
model! {
    RpgDungeonRun,
    table: "rpg_dungeon_runs",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        dungeon_id: Pk [required],

        // ACTIVE | COMPLETED | LEFT | DEFEATED
        status: text [default: "ACTIVE"],
        // Étages copiés à l'entrée : modifier le donjon ne touche pas aux parties déjà lancées.
        boss_names: json [default: "[]"],
        floors_cleared: int [default: 0],
        xp_earned: int [default: 0],
        coins_earned: int [default: 0],
        // Butin en attente : [{ itemName, emoji }].
        loot: json [default: "[]"],

        started_at: timestamp_tz [auto_now],
        // Dernière action du joueur. Au-delà du délai d'inactivité, la partie compte comme perdue.
        last_action_at: timestamp_tz [auto_now],
        ended_at: timestamp_tz [nullable],

        profile_id: Pk [required],
    },
    relations: {
        belongs_to: RpgDungeon via dungeon_id [cascade],
        belongs_to: RpgProfile via profile_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, user_id, status),
            (dungeon_id, user_id, started_at),
        ],
    },
}
