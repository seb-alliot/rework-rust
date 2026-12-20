use runique::prelude::*;

model! {
    RecruitmentCandidature,
    table: "recruitment_candidatures",
    pk: id => Pk,
    enums: {
        CandidatureStatus: [
            Pending = "PENDING",
            Oral = "ORAL",
            Approved = "APPROVED",
            Rejected = "REJECTED",
            AutoRejected = "AUTO_REJECTED",
        ],
        OralResult: [
            Pending = "PENDING",
            Passed = "PASSED",
            Failed = "FAILED",
        ],
    },
    {
        guild_id: text [required],

        // Identifying fields (can be submitted or parsed)
        discord_id: text [nullable],
        username: text [nullable],
        email: text [nullable],

        status: choice [enum(CandidatureStatus), default: "PENDING"],
        // Étape en cours du parcours quand status = ORAL.
        step_index: int [default: 0],

        // The raw submission from Google Forms / Webhook
        data: json [required],

        // Internal notes from staff
        notes: text [nullable],

        // Rejection
        rejection_reason: text [nullable],
        auto_rejected: bool [default: false],
        auto_reject_reason: text [nullable],

        // Oral interview
        oral_result: choice [enum(OralResult), nullable],
        oral_notes: text [nullable],

        // Ticket Discord
        ticket_channel_id: text [nullable],

        // Staff linkage (after acceptance)
        assigned_tutor_id: text [nullable],
        staff_member_id: text [nullable],

        // Reapply cooldown
        reapply_after: timestamp_tz [nullable],

        // Who processed this candidature
        processed_by_user_id: text [nullable],

        // Link to custom form if using custom form builder
        form_id: Pk [nullable],
        custom_form_id: Pk [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        belongs_to: RecruitmentForm via form_id [set_null],
        belongs_to: CustomForm via custom_form_id [set_null],
    },
    meta: {
        indexes: [
            (guild_id, status),
            (guild_id, discord_id),
            (form_id, created_at),
        ],
    },
}
