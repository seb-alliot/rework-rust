use runique::prelude::*;

model! {
    SimulationScenario,
    table: "simulation_scenarios",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],

        title: text [required],
        description: text [default: ""],
        // EASY | MEDIUM | HARD
        difficulty: text [default: "MEDIUM"],
        enabled: bool [default: true],

        // Tableau de ScenarioStep - voir @kotbo/shared
        steps: json_binary [required],

        created_by_id: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "simulation_scenarios_guildId_fkey",
        has_many: SimulationSession via scenario_id as sessions,
    },
    meta: {
        indexes: [
            (guild_id, enabled) as "simulation_scenarios_guildId_enabled_idx",
        ],
    },
}
