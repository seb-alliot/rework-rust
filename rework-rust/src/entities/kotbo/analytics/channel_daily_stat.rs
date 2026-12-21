use runique::prelude::*;

model! {
    ChannelDailyStat,
    table: "channel_daily_stats",
    columns: camelCase,
    pk: (guild_id, channel_id, date_key),
    {
        guild_id: text [required],
        channel_id: text [required],
        // YYYY-MM-DD
        date_key: text [required],

        messages_count: int [default: 0],
        unique_authors: int [default: 0],
        voice_minutes: int [default: 0],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "channel_daily_stats_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, date_key) as "channel_daily_stats_guildId_dateKey_idx",
        ],
    },
}
