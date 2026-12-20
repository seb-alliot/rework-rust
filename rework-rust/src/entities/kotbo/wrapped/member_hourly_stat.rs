use runique::prelude::*;

// Messages par membre et par heure (UTC).
model! {
    MemberHourlyStat,
    table: "member_hourly_stats",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        // YYYY-MM-DD
        date_key: text [required],
        hour: int [required],
        messages_count: int [default: 0],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, user_id, date_key, hour)],
        indexes: [
            (user_id),
            (date_key),
        ],
    },
}
