use runique::prelude::*;

model! {
    ModulePerformanceStat,
    table: "module_performance_stats",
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
        error_types: json [nullable],

        // Succès
        success_count: int [default: 0],
        // percentage
        success_rate: float [default: 0],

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
