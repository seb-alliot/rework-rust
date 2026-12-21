use runique::prelude::*;

model! {
    StaffBlacklist,
    table: "staff_blacklist",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        staff_user_id: Pk [required],
        issued_by_user_id: text [required],

        reason: text [required],
        start_date: timestamp [auto_now],
        // null = indéterminé/permanent
        end_date: timestamp [nullable],
        is_active: bool [default: true],

        notes: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: StaffMember via staff_user_id [cascade, cascade] as "staff_blacklist_staffUserId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, staff_user_id, is_active) as "staff_blacklist_guildId_staffUserId_isActive_idx",
            (guild_id, is_active, end_date) as "staff_blacklist_guildId_isActive_endDate_idx",
        ],
    },
}
