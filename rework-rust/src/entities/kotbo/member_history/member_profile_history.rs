use runique::prelude::*;

model! {
    MemberProfileHistory,
    table: "member_profile_history",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        // 'username' | 'displayName' | 'avatar' | 'bio' | 'tag' | 'pronouns'
        field: text [required],
        old_value: text [nullable],
        new_value: text [nullable],
        recorded_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, user_id, field),
            (guild_id, user_id, recorded_at),
            (user_id, field),
        ],
    },
}
