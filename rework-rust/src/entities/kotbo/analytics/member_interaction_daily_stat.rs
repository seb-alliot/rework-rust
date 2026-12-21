use runique::prelude::*;

// Qui répond à qui, et qui mentionne qui : un compteur par paire et par jour,
// jamais le contenu. Suit Guild.analyticsEnabled.
model! {
    MemberInteractionDailyStat,
    table: "member_interaction_daily_stats",
    columns: camelCase,
    pk: (guild_id, date_key, user_id, target_user_id),
    {
        guild_id: text [required],
        // YYYY-MM-DD
        date_key: text [required],
        // auteur du message
        user_id: text [required],
        // membre à qui il répond ou qu'il mentionne
        target_user_id: text [required],

        replies: int [default: 0],
        mentions: int [default: 0],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "member_interaction_daily_stats_guildId_fkey",
    },
}
