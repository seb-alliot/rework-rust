use runique::prelude::*;

// Photo du classement RP à la clôture d'une saison. Distinct de
// `SeasonSnapshot` (qui archive l'XP) : les deux classements coexistent, seul
// le RP est remis à zéro.
model! {
    RankedSeasonEntry,
    table: "ranked_season_entries",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        season_id: Pk [required],
        user_id: text [required],

        rp: int [default: 0],
        rank: int [default: 0],
        tier_key: text [default: "BRONZE_1"],
        peak_rp: int [default: 0],
        best_streak: int [default: 0],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "ranked_season_entries_guildId_fkey",
        belongs_to: LevelingSeason via season_id [cascade, cascade] as "ranked_season_entries_seasonId_fkey",
    },
    meta: {
        unique_together: [
            (season_id, user_id) as "ranked_season_entries_seasonId_userId_key",
        ],
        indexes: [
            (guild_id, season_id) as "ranked_season_entries_guildId_seasonId_idx",
            (season_id, rp) as "ranked_season_entries_seasonId_rp_idx",
        ],
    },
}
