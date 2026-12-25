use runique::prelude::*;

model! {
    MemberDailyStat,
    table: "member_daily_stats",
    columns: camelCase,
    pk: (guild_id, user_id, date_key),
    {
        guild_id: text [required],
        user_id: text [required],
        // YYYY-MM-DD
        date_key: text [required],

        messages_count: int [default: 0],
        voice_minutes: int [default: 0],
        reactions_count: int [default: 0],
        threads_created: int [default: 0],
        replies_count: int [default: 0],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "member_daily_stats_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, date_key) as "member_daily_stats_guildId_dateKey_idx",
            (user_id, date_key) as "member_daily_stats_userId_dateKey_idx",
        ],
    },
}
