use runique::prelude::*;

model! {
    WelcomeExperiment,
    table: "welcome_experiments",
    columns: camelCase,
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
        variants: json_binary [required],
        winner_key: text [nullable],

        started_at: timestamp [nullable],
        stopped_at: timestamp [nullable],

        created_by_id: text [required],
        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "welcome_experiments_guildId_fkey",
        has_many: WelcomeExperimentAssignment via experiment_id as assignments,
    },
    meta: {
        indexes: [
            (guild_id, status) as "welcome_experiments_guildId_status_idx",
        ],
    },
}
