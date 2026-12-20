use runique::prelude::*;

// Photo du classement RP à la clôture d'une saison. Distinct de
// `SeasonSnapshot` (qui archive l'XP) : les deux classements coexistent, seul
// le RP est remis à zéro.
model! {
    RankedSeasonEntry,
    table: "ranked_season_entries",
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
            (season_id, rp),
        ],
    },
}
