use runique::prelude::*;

model! {
    SimulationSession,
    table: "simulation_sessions",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        scenario_id: Pk [required],

        trainee_id: text [required],
        trainee_name: text [required],
        channel_id: text [required],

        // RUNNING | COMPLETED | ABANDONED
        status: text [default: "RUNNING"],

        // Index de l'étape en cours ; -1 une fois la session terminée
        current_step: int [default: 0],

        // Identifiant du webhook utilisé pour injecter les faux messages, conservé
        // pour supprimer les messages du bac à sable à la clôture.
        webhook_id: text [nullable],
        // Messages injectés, à nettoyer en fin de session
        posted_message_ids: array(text) [nullable, default: []],

        // ── Résultats, calculés à la clôture ───────────────────────────────────────
        score: int [default: 0],
        max_score: int [default: 0],
        score_percent: int [default: 0],
        correct_count: int [default: 0],
        partial_count: int [default: 0],
        missed_count: int [default: 0],
        average_response_ms: int [default: 0],
        // Conseils d'amélioration issus des étapes ratées
        advice: array(text) [nullable, default: []],

        started_at: timestamp [auto_now],
        completed_at: timestamp [nullable],
    },
    relations: {
        belongs_to: SimulationScenario via scenario_id [cascade, cascade] as "simulation_sessions_scenarioId_fkey",
        belongs_to: Guild via guild_id [cascade, cascade] as "simulation_sessions_guildId_fkey",
        has_many: SimulationAnswer via session_id as answers,
    },
    meta: {
        indexes: [
            (guild_id, started_at) as "simulation_sessions_guildId_startedAt_idx",
            (guild_id, trainee_id, started_at) as "simulation_sessions_guildId_traineeId_startedAt_idx",
            (guild_id, status) as "simulation_sessions_guildId_status_idx",
        ],
    },
}
