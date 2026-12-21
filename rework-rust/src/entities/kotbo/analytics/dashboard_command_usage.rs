use runique::prelude::*;

model! {
    DashboardCommandUsage,
    table: "dashboard_command_usages",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        command_name: text [required],
        user_id: text [nullable],
        count: int [default: 1],
        last_used_at: timestamp [auto_now],
    },
    meta: {
        unique_together: [
            (guild_id, command_name, user_id) as "dashboard_command_usages_guildId_commandName_userId_key",
        ],
        indexes: [
            (guild_id, command_name) as "dashboard_command_usages_guildId_commandName_idx",
        ],
    },
}
