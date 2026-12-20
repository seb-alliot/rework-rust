use runique::prelude::*;

model! {
    StaffResignation,
    table: "staff_resignations",
    pk: id => Pk,
    enums: {
        ResignationStatus: [
            Pending = "PENDING",
            Approved = "APPROVED",
            Rejected = "REJECTED",
        ],
    },
    {
        guild_id: text [required],
        // ID du StaffMember (clé primaire cuid)
        staff_user_id: Pk [required],
        reason: text [required],
        status: choice [enum(ResignationStatus), default: "PENDING"],

        // ID Discord du manager
        decision_by_user_id: text [nullable],
        decision_note: text [nullable],
        decided_at: timestamp_tz [nullable],

        // ID du message MP Discord envoyé au membre lors de la soumission
        discord_mp_message_id: text [nullable],
        // ID du salon ticket Discord ouvert pour la discussion
        ticket_channel_id: text [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        belongs_to: StaffMember via staff_user_id [cascade],
    },
    meta: {
        indexes: [(guild_id, status)],
    },
}
