use runique::prelude::*;

model! {
    LevelingSeason,
    table: "leveling_seasons",
    pk: id => Pk,
    enums: {
        SeasonStatus: [
            Upcoming = "UPCOMING",
            Active = "ACTIVE",
            Ended = "ENDED",
        ],
    },
    {
        guild_id: text [required],
        name: text [required],
        number: int [required],

        status: choice [enum(SeasonStatus), default: "UPCOMING"],

        start_date: timestamp_tz [required],
        end_date: timestamp_tz [required],

        // Récompenses de fin de saison : `[{ rank, roleId, coins }]`, validées par
        // `validateSeasonRewards` (@kotbo/shared).
        rewards: json [nullable],

        // Paliers d'XP : `[{ minXp, roleId, coins, rotate? }]`, validés par
        // `validateSeasonTiers` (@kotbo/shared).
        tiers: json [nullable],

        // Rôle exclusif attribué au top 1
        top_role_id: text [nullable],

        // Salon où annoncer l'ouverture et la clôture. Vide = aucune annonce.
        announce_channel_id: text [nullable],

        // À la clôture, une saison de même durée prend la suite, sauf si une autre
        // est déjà prévue.
        auto_renew: bool [default: false],

        // Rappel dans le salon d'annonce pendant les dernières 24 h.
        remind_before_end: bool [default: false],
        // Rappel déjà envoyé ; remis à vide quand la date de fin change.
        reminder_sent_at: timestamp_tz [nullable],

        // Leaderboard final archivé (JSON: [{ userId, xp, level, rank }])
        final_leaderboard: json [nullable],

        // Ce qui a réellement été donné à la clôture : `SeasonRewardOutcome[]`
        // (@kotbo/shared), relu par `readSeasonRewardOutcomes`.
        granted_rewards: json [nullable],

        // Bilan chiffré figé à la clôture : `SeasonStats` (@kotbo/shared), pour
        // comparer les saisons au-delà des 100 membres figés au classement.
        stats: json [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        has_many: SeasonBaseline via season_id as baselines,
        has_many: SeasonSnapshot via season_id as snapshots,
        has_many: RankedSeasonEntry via season_id as ranked_entries,
    },
    meta: {
        unique_together: [(guild_id, number)],
        indexes: [(guild_id, status)],
    },
}
