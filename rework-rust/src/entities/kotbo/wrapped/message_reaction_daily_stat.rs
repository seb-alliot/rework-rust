use runique::prelude::*;

// Réactions reçues par message et par jour. Les jours passés ne gardent que le haut du classement.
model! {
    MessageReactionDailyStat,
    table: "message_reaction_daily_stats",
    pk: id => Pk,
    {
        guild_id: text [required],
        // YYYY-MM-DD
        date_key: text [required],
        channel_id: text [required],
        message_id: text [required],
        reactions_count: int [default: 0],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, date_key, channel_id, message_id) as "message_reaction_daily_stats_key"],
        indexes: [(date_key)],
    },
}
