use runique::prelude::*;

model! {
    SimulationScenario,
    table: "simulation_scenarios",
    pk: id => Pk,
    {
        guild_id: text [required],

        title: text [required],
        description: text [default: ""],
        // EASY | MEDIUM | HARD
        difficulty: text [default: "MEDIUM"],
        enabled: bool [default: true],

        // Tableau de ScenarioStep - voir @kotbo/shared
        steps: json [required],

        created_by_id: text [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        has_many: SimulationSession via scenario_id as sessions,
    },
    meta: {
        indexes: [(guild_id, enabled)],
    },
}
