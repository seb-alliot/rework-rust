use runique::prelude::*;

model! {
    LinkedAccount,
    table: "linked_accounts",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        LinkedAccountType as "LinkedAccountType": [
            Manual = "MANUAL",
            Automatic = "AUTOMATIC",
        ],
        LinkedAccountStatus as "LinkedAccountStatus": [
            Pending = "PENDING",
            Validated = "VALIDATED",
            Rejected = "REJECTED",
        ],
    },
    {
        guild_id: text [required],

        user1_id: text [required],
        user2_id: text [required],

        kind: choice [enum(LinkedAccountType), default: "MANUAL", column: "type"],
        status: choice [enum(LinkedAccountStatus), default: "VALIDATED"],

        reason: text [nullable],
        // Pour stocker les preuves de détection
        metadata: json_binary [nullable],

        // Si manuel, qui l'a fait
        linked_by_user_id: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "linked_accounts_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, user1_id, user2_id) as "linked_accounts_guildId_user1Id_user2Id_key",
        ],
        indexes: [
            (guild_id, user1_id) as "linked_accounts_guildId_user1Id_idx",
            (guild_id, user2_id) as "linked_accounts_guildId_user2Id_idx",
        ],
    },
}
