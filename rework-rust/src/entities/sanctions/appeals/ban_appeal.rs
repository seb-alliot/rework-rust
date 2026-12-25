use runique::prelude::*;

model! {
    BanAppeal,
    table: "ban_appeals",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        BanAppealStatus as "BanAppealStatus": [
            Pending = "PENDING",
            NeedsInfo = "NEEDS_INFO",
            Accepted = "ACCEPTED",
            Denied = "DENIED",
            DeniedPermanent = "DENIED_PERMANENT",
        ],
    },
    {
        guild_id: text [required],

        user_id: text [required],
        user_tag: text [nullable],
        avatar: text [nullable],

        // Réponses du formulaire au moment de la soumission (fieldId → valeur)
        data: json_binary [required],
        form_id: text [nullable],

        status: choice [enum(BanAppealStatus), default: "PENDING"],

        // Raison du ban telle que récupérée via l'API Discord à la soumission
        ban_reason: text [nullable],

        // Message embed posté dans le salon staff
        staff_channel_id: text [nullable],
        staff_message_id: text [nullable],

        // Cycle "Demander plus d'infos"
        info_request: text [nullable],
        info_response: text [nullable],
        info_requested_at: timestamp [nullable],
        messages: json_binary [default: "[]"],

        // Décision
        decided_by_user_id: text [nullable],
        decided_by_tag: text [nullable],
        decision_reason: text [nullable],
        decided_at: timestamp [nullable],
        dm_delivered: bool [default: false],

        // Sanctions visées par l'appel. Vide = appel de ban historique, adossé à
        // l'état de bannissement Discord plutôt qu'à une ligne de casier.

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "ban_appeals_guildId_fkey",
        has_many: BanAppealSanction via appeal_id as sanctions,
    },
    meta: {
        indexes: [
            (guild_id, status) as "ban_appeals_guildId_status_idx",
            (guild_id, user_id) as "ban_appeals_guildId_userId_idx",
        ],
    },
}
