use runique::prelude::*;

model! {
    BanAppeal,
    table: "ban_appeals",
    pk: id => Pk,
    enums: {
        BanAppealStatus: [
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
        data: json [required],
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
        info_requested_at: timestamp_tz [nullable],
        messages: json [default: "[]"],

        // Décision
        decided_by_user_id: text [nullable],
        decided_by_tag: text [nullable],
        decision_reason: text [nullable],
        decided_at: timestamp_tz [nullable],
        dm_delivered: bool [default: false],

        // Sanctions visées par l'appel. Vide = appel de ban historique, adossé à
        // l'état de bannissement Discord plutôt qu'à une ligne de casier.

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        has_many: BanAppealSanction via appeal_id as sanctions,
    },
    meta: {
        indexes: [
            (guild_id, status),
            (guild_id, user_id),
        ],
    },
}
