use runique::prelude::*;

model! {
    ModuleUsageStat,
    table: "module_usage_stats",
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
        action_breakdown: json [nullable],

        // Utilisateurs uniques
        unique_users: int [default: 0],
        // Array of { userId, count }
        top_users: json [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, module_name, date_key)],
        indexes: [
            (guild_id, date_key),
            (module_name, date_key),
        ],
    },
}
