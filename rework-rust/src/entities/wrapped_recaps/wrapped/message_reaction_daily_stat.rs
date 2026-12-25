use runique::prelude::*;

// Réactions reçues par message et par jour. Les jours passés ne gardent que le haut du classement.
model! {
    MessageReactionDailyStat,
    table: "message_reaction_daily_stats",
    columns: camelCase,
    pk: (guild_id, date_key, channel_id, message_id),
    {
        guild_id: text [required],
        // YYYY-MM-DD
        date_key: text [required],
        channel_id: text [required],
        message_id: text [required],
        reactions_count: int [default: 0],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "message_reaction_daily_stats_guildId_fkey",
    },
    meta: {
        indexes: [
            (date_key) as "message_reaction_daily_stats_dateKey_idx",
        ],
    },
}
