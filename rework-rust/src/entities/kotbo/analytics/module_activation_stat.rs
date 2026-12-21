use runique::prelude::*;

model! {
    ModuleActivationStat,
    table: "module_activation_stats",
    columns: camelCase,
    pk: id => Pk,
    {
        // null = global (tous serveurs)
        guild_id: text [nullable],
        // ex: "dailyAlgo", "sanction", "ticket", etc.
        module_name: text [required],
        enabled: bool [default: false],

        // Configuration spécifique au module
        // Pour stocker des configs spécifiques
        config: json_binary [nullable],

        activated_at: timestamp [nullable],
        deactivated_at: timestamp [nullable],
        last_used_at: timestamp [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "module_activation_stats_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, module_name) as "module_activation_stats_guildId_moduleName_key",
        ],
        indexes: [
            (guild_id, enabled) as "module_activation_stats_guildId_enabled_idx",
            (module_name, enabled) as "module_activation_stats_moduleName_enabled_idx",
        ],
    },
}
