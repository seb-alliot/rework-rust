use runique::prelude::*;

// Main account chosen by the staff for a group of linked accounts. Without a
// row, it is the oldest Discord account.
model! {
    LinkedAccountPrimary,
    table: "linked_account_primaries",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        set_by_user_id: text [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "linked_account_primaries_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, user_id) as "linked_account_primaries_guildId_userId_key",
        ],
    },
}
