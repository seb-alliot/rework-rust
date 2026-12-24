use runique::prelude::*;

// Weekly availability of a staff member, for the planning.
model! {
    StaffAvailability,
    table: "staff_availabilities",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // Discord id
        user_id: text [required],
        // day * 24 + hour, in UTC, Monday = 0
        cells: array(i32) [nullable, default: []],

        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "staff_availabilities_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, user_id) as "staff_availabilities_guildId_userId_key",
        ],
    },
}
