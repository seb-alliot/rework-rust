use runique::prelude::*;

model! {
    StaffBlacklist,
    table: "staff_blacklist",
    pk: id => Pk,
    {
        guild_id: text [required],
        staff_user_id: Pk [required],
        issued_by_user_id: text [required],

        reason: text [required],
        start_date: timestamp_tz [auto_now],
        // null = indéterminé/permanent
        end_date: timestamp_tz [nullable],
        is_active: bool [default: true],

        notes: text [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: StaffMember via staff_user_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, staff_user_id, is_active),
            (guild_id, is_active, end_date),
        ],
    },
}
