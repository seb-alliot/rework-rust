use runique::prelude::*;

// Partie de donjon d'un joueur. Le butin reste en attente ici tant que le joueur n'est pas
// sorti : une défaite le fait perdre en entier.
model! {
    RpgDungeonRun,
    table: "rpg_dungeon_runs",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        dungeon_id: Pk [required],

        // ACTIVE | COMPLETED | LEFT | DEFEATED
        status: text [default: "ACTIVE"],
        // Étages copiés à l'entrée : modifier le donjon ne touche pas aux parties déjà lancées.
        boss_names: array(text) [nullable, default: []],
        floors_cleared: int [default: 0],
        xp_earned: int [default: 0],
        coins_earned: int [default: 0],
        // Butin en attente : [{ itemName, emoji }].
        loot: json_binary [default: "[]"],

        started_at: timestamp [auto_now],
        // Dernière action du joueur. Au-delà du délai d'inactivité, la partie compte comme perdue.
        last_action_at: timestamp [auto_now],
        ended_at: timestamp [nullable],
    },
    relations: {
        belongs_to: RpgDungeon via dungeon_id [cascade, cascade] as "rpg_dungeon_runs_dungeonId_fkey",
        belongs_to: RpgProfile via (guild_id, user_id) to (guild_id, user_id) [cascade, cascade] as "rpg_dungeon_runs_guildId_userId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, user_id, status) as "rpg_dungeon_runs_guildId_userId_status_idx",
            (dungeon_id, user_id, started_at) as "rpg_dungeon_runs_dungeonId_userId_startedAt_idx",
        ],
    },
}
