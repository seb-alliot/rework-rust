use runique::prelude::*;

// Classement figé à la clôture. Depuis les saisons à référence, `xp` est l'XP
// gagnée pendant la saison ; avant, c'était l'XP totale du membre.
model! {
    SeasonSnapshot,
    table: "season_snapshots",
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

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        belongs_to: LevelingSeason via season_id [cascade],
    },
    meta: {
        unique_together: [(season_id, user_id)],
        indexes: [
            (guild_id, season_id),
            (season_id, xp),
        ],
    },
}
