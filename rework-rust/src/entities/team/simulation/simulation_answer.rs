use runique::prelude::*;

model! {
    SimulationAnswer,
    table: "simulation_answers",
    columns: camelCase,
    pk: id => Pk,
    {
        session_id: Pk [required],

        step_index: int [required],
        step_id: text [required],
        step_kind: text [required],

        expected_action: text [required],
        expected_minutes: int [nullable],
        chosen_action: text [nullable],
        chosen_minutes: int [nullable],

        correct: bool [default: false],
        partially_correct: bool [default: false],
        points: int [default: 0],
        max_points: int [default: 0],
        slow: bool [default: false],
        reason: text [default: ""],

        // Temps de réaction depuis l'injection de l'incident
        response_ms: int [default: 0],

        // Horodatage de l'injection, pour recalculer un temps de réaction
        posted_at: timestamp [auto_now],
        answered_at: timestamp [nullable],
    },
    relations: {
        belongs_to: SimulationSession via session_id [cascade, cascade] as "simulation_answers_sessionId_fkey",
    },
    meta: {
        unique_together: [
            (session_id, step_index) as "simulation_answers_sessionId_stepIndex_key",
        ],
        indexes: [
            (session_id, step_index) as "simulation_answers_sessionId_stepIndex_idx",
        ],
    },
}
