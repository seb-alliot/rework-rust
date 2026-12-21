use runique::prelude::*;

model! {
    ModulePerformanceStat,
    table: "module_performance_stats",
    columns: camelCase,
    pk: id => Pk,
    {
        // null = global
        guild_id: text [nullable],
        module_name: text [required],
        // YYYY-MM-DD
        date_key: text [required],

        // Performance
        avg_execution_time_ms: float [default: 0],
        max_execution_time_ms: float [default: 0],
        min_execution_time_ms: float [default: 0],
        total_executions: int [default: 0],

        // Erreurs
        error_count: int [default: 0],
        // percentage
        error_rate: float [default: 0],
        // { "timeout": 5, "permission": 2, etc. }
        error_types: json_binary [nullable],

        // Succès
        success_count: int [default: 0],
        // percentage
        success_rate: float [default: 0],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "module_performance_stats_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, module_name, date_key) as "module_performance_stats_guildId_moduleName_dateKey_key",
        ],
        indexes: [
            (guild_id, date_key) as "module_performance_stats_guildId_dateKey_idx",
            (module_name, date_key) as "module_performance_stats_moduleName_dateKey_idx",
        ],
    },
}
