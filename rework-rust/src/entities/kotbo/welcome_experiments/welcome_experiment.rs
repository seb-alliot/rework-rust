use runique::prelude::*;

model! {
    WelcomeExperiment,
    table: "welcome_experiments",
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        hypothesis: text [nullable],
        // DRAFT | RUNNING | STOPPED
        status: text [default: "DRAFT"],
        // retained_d1 | retained_d7 | retained_d30 | activated_d7
        primary_metric: text [default: "retained_d7"],
        // [{ key, name, weight, message, imageEnabled, threadEnabled }]
        variants: json [required],
        winner_key: text [nullable],

        started_at: timestamp_tz [nullable],
        stopped_at: timestamp_tz [nullable],

        created_by_id: text [required],
        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        has_many: WelcomeExperimentAssignment via experiment_id as assignments,
    },
    meta: {
        indexes: [(guild_id, status)],
    },
}
