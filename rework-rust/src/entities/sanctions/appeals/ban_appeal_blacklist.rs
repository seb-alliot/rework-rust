use runique::prelude::*;

model! {
    BanAppealBlacklist,
    table: "ban_appeal_blacklist",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        reason: text [nullable],

        added_by_user_id: text [nullable],
        added_by_tag: text [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "ban_appeal_blacklist_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, user_id) as "ban_appeal_blacklist_guildId_userId_key",
        ],
    },
}
