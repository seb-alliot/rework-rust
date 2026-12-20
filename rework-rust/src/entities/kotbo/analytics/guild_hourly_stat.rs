use runique::prelude::*;

model! {
    GuildHourlyStat,
    table: "guild_hourly_stats",
    pk: id => Pk,
    {
        guild_id: text [required],
        // YYYY-MM-DD
        date_key: text [required],
        // 0-23
        hour: int [required],

        messages_count: int [default: 0],
        voice_minutes: int [default: 0],
        joins_count: int [default: 0],
        leaves_count: int [default: 0],
        reactions_count: int [default: 0],
        threads_count: int [default: 0],

        online_members: int [default: 0],
        voice_members: int [default: 0],
        active_members: int [default: 0],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, date_key, hour)],
    },
}
