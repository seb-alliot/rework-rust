use runique::prelude::*;

model! {
    LevelingSeason,
    table: "leveling_seasons",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        SeasonStatus as "SeasonStatus": [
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

        start_date: timestamp [required],
        end_date: timestamp [required],

        // Récompenses de fin de saison : `[{ rank, roleId, coins }]`, validées par
        // `validateSeasonRewards` (@kotbo/shared).
        rewards: json_binary [nullable],

        // Paliers d'XP : `[{ minXp, roleId, coins, rotate? }]`, validés par
        // `validateSeasonTiers` (@kotbo/shared).
        tiers: json_binary [nullable],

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
        reminder_sent_at: timestamp [nullable],

        // Leaderboard final archivé (JSON: [{ userId, xp, level, rank }])
        final_leaderboard: json_binary [nullable],

        // Ce qui a réellement été donné à la clôture : `SeasonRewardOutcome[]`
        // (@kotbo/shared), relu par `readSeasonRewardOutcomes`.
        granted_rewards: json_binary [nullable],

        // Bilan chiffré figé à la clôture : `SeasonStats` (@kotbo/shared), pour
        // comparer les saisons au-delà des 100 membres figés au classement.
        stats: json_binary [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "leveling_seasons_guildId_fkey",
        has_many: SeasonBaseline via season_id as baselines,
        has_many: SeasonSnapshot via season_id as snapshots,
        has_many: RankedSeasonEntry via season_id as ranked_entries,
    },
    meta: {
        unique_together: [
            (guild_id, number) as "leveling_seasons_guildId_number_key",
        ],
        indexes: [
            (guild_id, status) as "leveling_seasons_guildId_status_idx",
        ],
    },
}
