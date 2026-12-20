use runique::prelude::*;

model! {
    BanAppealBlacklist,
    table: "ban_appeal_blacklist",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        reason: text [nullable],

        added_by_user_id: text [nullable],
        added_by_tag: text [nullable],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, user_id)],
    },
}
