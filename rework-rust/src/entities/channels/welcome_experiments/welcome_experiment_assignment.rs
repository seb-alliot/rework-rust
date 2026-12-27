use runique::prelude::*;

model! {
    WelcomeExperimentAssignment,
    table: "welcome_experiment_assignments",
    columns: camelCase,
    pk: id => Pk,
    {
        experiment_id: Pk [required],
        guild_id: text [required],
        user_id: text [required],
        variant_key: text [required],
        assigned_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: WelcomeExperiment via experiment_id [cascade, cascade] as "welcome_experiment_assignments_experimentId_fkey",
    },
    meta: {
        unique_together: [
            (experiment_id, user_id) as "welcome_experiment_assignments_experimentId_userId_key",
        ],
        indexes: [
            (experiment_id, variant_key) as "welcome_experiment_assignments_experimentId_variantKey_idx",
            (guild_id) as "welcome_experiment_assignments_guildId_idx",
        ],
    },
}
