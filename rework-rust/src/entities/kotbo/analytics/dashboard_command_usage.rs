use runique::prelude::*;

model! {
    DashboardCommandUsage,
    table: "dashboard_command_usages",
    pk: id => Pk,
    {
        guild_id: text [required],
        command_name: text [required],
        user_id: text [nullable],
        count: int [default: 1],
        last_used_at: timestamp_tz [auto_now],
    },
    meta: {
        unique_together: [(guild_id, command_name, user_id)],
        indexes: [(guild_id, command_name)],
    },
}
