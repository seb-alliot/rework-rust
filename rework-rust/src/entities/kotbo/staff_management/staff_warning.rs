use runique::prelude::*;

model! {
    StaffWarning,
    table: "staff_warnings",
    pk: id => Pk,
    {
        guild_id: text [required],
        staff_user_id: Pk [required],
        issued_by_user_id: text [required],

        reason: text [required],
        // Type de warn staff
        kind: text [default: "staff_warning"],
        // null = permanent
        expires_at: timestamp_tz [nullable],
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
            (guild_id, expires_at),
        ],
    },
}
