use runique::prelude::*;

model! {
    BumpState,
    table: "bump_states",
    pk: id => Pk,
    {
        guild_id: text [required],

        // Clé du fournisseur détecté : disboard | discadia | dsme | disforge
        provider: text [required],
        // Libellé lisible, conservé pour ne pas dépendre du registre au moment de l'affichage.
        provider_label: text [required],

        last_bump_at: timestamp_tz [required],
        last_bump_user_id: text [nullable],
        // Salon Discord où le dernier bump a été observé - sert de salon de rappel par défaut.
        last_channel_id: text [required],

        // Prochaine fenêtre de bump estimée (lastBumpAt + cooldown connu du fournisseur).
        next_bump_at: timestamp_tz [required],
        // Vrai une fois le rappel envoyé pour cette fenêtre.
        reminded: bool [default: false],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, provider)],
        indexes: [(next_bump_at, reminded)],
    },
}
