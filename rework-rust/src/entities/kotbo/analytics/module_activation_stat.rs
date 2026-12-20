use runique::prelude::*;

model! {
    ModuleActivationStat,
    table: "module_activation_stats",
    pk: id => Pk,
    {
        // null = global (tous serveurs)
        guild_id: text [nullable],
        // ex: "dailyAlgo", "sanction", "ticket", etc.
        module_name: text [required],
        enabled: bool [default: false],

        // Configuration spécifique au module
        // Pour stocker des configs spécifiques
        config: json [nullable],

        activated_at: timestamp_tz [nullable],
        deactivated_at: timestamp_tz [nullable],
        last_used_at: timestamp_tz [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, module_name)],
        indexes: [
            (guild_id, enabled),
            (module_name, enabled),
        ],
    },
}
