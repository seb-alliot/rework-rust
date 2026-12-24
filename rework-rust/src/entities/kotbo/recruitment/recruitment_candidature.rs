use runique::prelude::*;

model! {
    RecruitmentCandidature,
    table: "recruitment_candidatures",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        CandidatureStatus as "CandidatureStatus": [
            Pending = "PENDING",
            Oral = "ORAL",
            Approved = "APPROVED",
            Rejected = "REJECTED",
            AutoRejected = "AUTO_REJECTED",
        ],
        OralResult as "OralResult": [
            Pending = "PENDING",
            Passed = "PASSED",
            Failed = "FAILED",
        ],
    },
    {
        guild_id: text [required],
        // Guild of the network where the row was created.
        origin_guild_id: text [nullable],

        // Identifying fields (can be submitted or parsed)
        discord_id: text [nullable],
        username: text [nullable],
        email: text [nullable],

        status: choice [enum(CandidatureStatus), default: "PENDING"],
        // Étape en cours du parcours quand status = ORAL.
        step_index: int [default: 0],

        // The raw submission from Google Forms / Webhook
        data: json_binary [required],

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
        reapply_after: timestamp [nullable],

        // Who processed this candidature
        processed_by_user_id: text [nullable],

        // Link to custom form if using custom form builder
        form_id: Pk [nullable],
        custom_form_id: Pk [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "recruitment_candidatures_guildId_fkey",
        belongs_to: RecruitmentForm via form_id [set_null, cascade] as "recruitment_candidatures_formId_fkey",
        belongs_to: CustomForm via custom_form_id [set_null, cascade] as "recruitment_candidatures_customFormId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, status) as "recruitment_candidatures_guildId_status_idx",
            (guild_id, discord_id) as "recruitment_candidatures_guildId_discordId_idx",
            (form_id, created_at) as "recruitment_candidatures_formId_createdAt_idx",
        ],
    },
}
