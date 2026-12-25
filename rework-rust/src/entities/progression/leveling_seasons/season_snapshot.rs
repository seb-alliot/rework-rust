use runique::prelude::*;

// Classement figé à la clôture. Depuis les saisons à référence, `xp` est l'XP
// gagnée pendant la saison ; avant, c'était l'XP totale du membre.
model! {
    SeasonSnapshot,
    table: "season_snapshots",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        season_id: Pk [required],
        user_id: text [required],

        xp: int [default: 0],
        level: int [default: 0],
        rank: int [default: 0],

        messages_count: int [default: 0],
        voice_minutes: int [default: 0],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "season_snapshots_guildId_fkey",
        belongs_to: LevelingSeason via season_id [cascade, cascade] as "season_snapshots_seasonId_fkey",
    },
    meta: {
        unique_together: [
            (season_id, user_id) as "season_snapshots_seasonId_userId_key",
        ],
        indexes: [
            (guild_id, season_id) as "season_snapshots_guildId_seasonId_idx",
            (season_id, xp) as "season_snapshots_seasonId_xp_idx",
        ],
    },
}
