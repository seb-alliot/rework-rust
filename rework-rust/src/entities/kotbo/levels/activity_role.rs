use runique::prelude::*;

// Role that follows activity: given above the threshold over the period,
// taken back below it.
model! {
    ActivityRole,
    table: "activity_roles",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        role_id: text [required],
        // messages | voice (minutes)
        metric: text [default: "messages"],
        threshold: int [required],
        period_days: int [default: 7],
        remove_inactive: bool [default: true],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "activity_roles_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, role_id) as "activity_roles_guildId_roleId_key",
        ],
    },
}
