use runique::prelude::*;

model! {
    MemberProfileHistory,
    table: "member_profile_history",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        // 'username' | 'displayName' | 'avatar' | 'bio' | 'tag' | 'pronouns'
        field: text [required],
        old_value: text [nullable],
        new_value: text [nullable],
        recorded_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "member_profile_history_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, user_id, field) as "member_profile_history_guildId_userId_field_idx",
            (guild_id, user_id, recorded_at) as "member_profile_history_guildId_userId_recordedAt_idx",
            (user_id, field) as "member_profile_history_userId_field_idx",
        ],
    },
}
