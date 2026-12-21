use runique::prelude::*;

model! {
    StaffEvaluation,
    table: "staff_evaluations",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        staff_user_id: text [required],
        // null = auto-généré
        evaluator_id: text [nullable],

        period_start: timestamp [required],
        period_end: timestamp [required],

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

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "staff_evaluations_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, staff_user_id) as "staff_evaluations_guildId_staffUserId_idx",
            (guild_id, period_end) as "staff_evaluations_guildId_periodEnd_idx",
        ],
    },
}
