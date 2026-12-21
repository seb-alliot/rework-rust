use runique::prelude::*;

model! {
    ModuleUsageStat,
    table: "module_usage_stats",
    columns: camelCase,
    pk: id => Pk,
    {
        // null = global
        guild_id: text [nullable],
        module_name: text [required],
        // YYYY-MM-DD
        date_key: text [required],

        // Compteurs d'utilisation
        command_executions: int [default: 0],
        api_calls: int [default: 0],
        event_triggers: int [default: 0],

        // Détails par type d'action
        // { "create": 10, "update": 5, "delete": 2 }
        action_breakdown: json_binary [nullable],

        // Utilisateurs uniques
        unique_users: int [default: 0],
        // Array of { userId, count }
        top_users: json_binary [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "module_usage_stats_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, module_name, date_key) as "module_usage_stats_guildId_moduleName_dateKey_key",
        ],
        indexes: [
            (guild_id, date_key) as "module_usage_stats_guildId_dateKey_idx",
            (module_name, date_key) as "module_usage_stats_moduleName_dateKey_idx",
        ],
    },
}
