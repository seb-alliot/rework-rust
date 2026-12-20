use runique::prelude::*;

model! {
    WelcomeExperimentAssignment,
    table: "welcome_assignments",
    pk: id => Pk,
    {
        experiment_id: Pk [required],
        guild_id: text [required],
        user_id: text [required],
        variant_key: text [required],
        assigned_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: WelcomeExperiment via experiment_id [cascade],
    },
    meta: {
        unique_together: [(experiment_id, user_id)],
        indexes: [(experiment_id, variant_key)],
    },
}
