use runique::prelude::*;

model! {
    MemberDailyStat,
    table: "member_daily_stats",
    pk: id => Pk,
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

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, user_id, date_key)],
        indexes: [
            (guild_id, date_key),
            (user_id, date_key),
        ],
    },
}
