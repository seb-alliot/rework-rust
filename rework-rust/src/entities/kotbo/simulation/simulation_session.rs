use runique::prelude::*;

model! {
    SimulationSession,
    table: "simulation_sessions",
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
        posted_message_ids: json [default: "[]"],

        // ── Résultats, calculés à la clôture ───────────────────────────────────────
        score: int [default: 0],
        max_score: int [default: 0],
        score_percent: int [default: 0],
        correct_count: int [default: 0],
        partial_count: int [default: 0],
        missed_count: int [default: 0],
        average_response_ms: int [default: 0],
        // Conseils d'amélioration issus des étapes ratées
        advice: json [default: "[]"],

        started_at: timestamp_tz [auto_now],
        completed_at: timestamp_tz [nullable],
    },
    relations: {
        belongs_to: SimulationScenario via scenario_id [cascade],
        belongs_to: Guild via guild_id [cascade],
        has_many: SimulationAnswer via session_id as answers,
    },
    meta: {
        indexes: [
            (guild_id, started_at),
            (guild_id, trainee_id, started_at),
            (guild_id, status),
        ],
    },
}
