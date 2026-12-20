use runique::prelude::*;

model! {
    LinkedAccount,
    table: "linked_accounts",
    pk: id => Pk,
    enums: {
        LinkedAccountType: [
            Manual = "MANUAL",
            Automatic = "AUTOMATIC",
        ],
        LinkedAccountStatus: [
            Pending = "PENDING",
            Validated = "VALIDATED",
            Rejected = "REJECTED",
        ],
    },
    {
        guild_id: text [required],

        user1_id: text [required],
        user2_id: text [required],

        kind: choice [enum(LinkedAccountType), default: "MANUAL"],
        status: choice [enum(LinkedAccountStatus), default: "VALIDATED"],

        reason: text [nullable],
        // Pour stocker les preuves de détection
        metadata: json [nullable],

        // Si manuel, qui l'a fait
        linked_by_user_id: text [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, user1_id, user2_id)],
        indexes: [
            (guild_id, user1_id),
            (guild_id, user2_id),
        ],
    },
}
