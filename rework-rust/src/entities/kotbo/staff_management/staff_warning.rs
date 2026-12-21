use runique::prelude::*;

model! {
    StaffWarning,
    table: "staff_warnings",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        staff_user_id: Pk [required],
        issued_by_user_id: text [required],

        reason: text [required],
        // Type de warn staff
        kind: text [default: "staff_warning", column: "type"],
        // null = permanent
        expires_at: timestamp [nullable],
        is_active: bool [default: true],

        notes: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: StaffMember via staff_user_id [cascade, cascade] as "staff_warnings_staffUserId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, staff_user_id, is_active) as "staff_warnings_guildId_staffUserId_isActive_idx",
            (guild_id, expires_at) as "staff_warnings_guildId_expiresAt_idx",
        ],
    },
}
