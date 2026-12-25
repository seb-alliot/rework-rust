use runique::prelude::*;

// Messages par membre et par heure (UTC).
model! {
    MemberHourlyStat,
    table: "member_hourly_stats",
    columns: camelCase,
    pk: (guild_id, user_id, date_key, hour),
    {
        guild_id: text [required],
        user_id: text [required],
        // YYYY-MM-DD
        date_key: text [required],
        hour: int [required],
        messages_count: int [default: 0],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "member_hourly_stats_guildId_fkey",
    },
    meta: {
        indexes: [
            (user_id) as "member_hourly_stats_userId_idx",
            (date_key) as "member_hourly_stats_dateKey_idx",
        ],
    },
}
