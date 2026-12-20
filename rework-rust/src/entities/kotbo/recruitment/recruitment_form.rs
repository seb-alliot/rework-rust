use runique::prelude::*;

// Custom form builder for recruitment
model! {
    RecruitmentForm,
    table: "recruitment_forms",
    pk: id => Pk,
    {
        guild_id: text [required],

        name: text [required],
        description: text [nullable],
        is_active: bool [default: true],

        // Form structure (JSON with questions, types, options, validation)
        structure: json [required],

        // API key for this form (for webhook authentication)
        api_key_id: text [nullable],

        // Statistics
        submissions_count: int [default: 0],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        has_many: RecruitmentCandidature via form_id as candidatures,
    },
    meta: {
        indexes: [(guild_id, is_active)],
    },
}
