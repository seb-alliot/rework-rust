use runique::prelude::*;

model! {
    RankedMember,
    table: "ranked_members",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],

        rp: int [default: 0],
        // Plus haut RP atteint dans la saison courante (le « Best » de la carte).
        peak_rp: int [default: 0],

        tier_key: text [default: "BRONZE_1"],
        // Palier occupé avant le dernier changement (le « Previous » de la carte).
        previous_tier_key: text [nullable],
        // Plus haut palier atteint dans la saison.
        peak_tier_key: text [nullable],

        // --- Série ---
        streak_days: int [default: 0],
        best_streak: int [default: 0],
        // Jour UTC (YYYY-MM-DD) de la dernière activité créditée.
        last_active_date: text [nullable],
        streak_freezes: int [default: 0],

        // --- Compteurs quotidiens (même porteur que `MemberLevel.dailyXp`) ---
        daily_rp: int [default: 0],
        daily_rp_date: text [nullable],
        daily_reactions: int [default: 0],

        // Jour UTC de la dernière facturation du decay, garde-fou anti double-perte.
        last_decay_date: text [nullable],

        // Cumul non réversible, sert aux statistiques et aux récompenses de saison.
        total_rp_earned: int [default: 0],
        // Retrait individuel du classement global (le serveur, lui, a sa config).
        global_opt_out: bool [default: false],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "ranked_members_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, user_id) as "ranked_members_guildId_userId_key",
        ],
        indexes: [
            (guild_id, rp) as "ranked_members_guildId_rp_idx",
            (guild_id, streak_days) as "ranked_members_guildId_streakDays_idx",
            (user_id) as "ranked_members_userId_idx",
        ],
    },
}
