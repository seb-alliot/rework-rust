use runique::prelude::*;

// Message topics per day and channel, never per member. The topic "_all"
// counts every classified message.
model! {
    AegisTopicDailyStat,
    table: "aegis_topic_daily_stats",
    columns: camelCase,
    pk: (guild_id, date_key, channel_id, topic),
    {
        guild_id: text [required],
        // YYYY-MM-DD (UTC)
        date_key: text [required],
        channel_id: text [required],
        topic: text [required],

        messages: int [default: 0],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "aegis_topic_daily_stats_guildId_fkey",
    },
}
