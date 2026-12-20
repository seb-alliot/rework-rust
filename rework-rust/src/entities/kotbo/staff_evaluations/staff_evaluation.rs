use runique::prelude::*;

model! {
    StaffEvaluation,
    table: "staff_evaluations",
    pk: id => Pk,
    {
        guild_id: text [required],
        staff_user_id: text [required],
        // null = auto-généré
        evaluator_id: text [nullable],

        period_start: timestamp_tz [required],
        period_end: timestamp_tz [required],

        // Métriques quantitatives
        total_messages: int [default: 0],
        total_voice_minutes: int [default: 0],
        sanctions_handled: int [default: 0],
        tickets_resolved: int [default: 0],
        meetings_attended: int [default: 0],
        meetings_total: int [default: 0],
        absence_days: int [default: 0],

        // Scores calculés (0-100)
        activity_score: int [default: 0],
        moderation_score: int [default: 0],
        presence_score: int [default: 0],
        overall_score: int [default: 0],

        // Tendance vs évaluation précédente
        // UP, DOWN, STABLE
        trend: text [default: "STABLE"],
        trend_delta: int [default: 0],

        // Commentaire du manager
        manager_note: text [nullable],

        // Statut
        // DRAFT, PUBLISHED, ACKNOWLEDGED
        status: text [default: "DRAFT"],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, staff_user_id),
            (guild_id, period_end),
        ],
    },
}
