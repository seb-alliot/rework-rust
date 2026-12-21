use runique::prelude::*;

model! {
    BumpState,
    table: "bump_states",
    columns: camelCase,
    pk: (guild_id, provider),
    {
        guild_id: text [required],

        // Clé du fournisseur détecté : disboard | discadia | dsme | disforge
        provider: text [required],
        // Libellé lisible, conservé pour ne pas dépendre du registre au moment de l'affichage.
        provider_label: text [required],

        last_bump_at: timestamp [required],
        last_bump_user_id: text [nullable],
        // Salon Discord où le dernier bump a été observé - sert de salon de rappel par défaut.
        last_channel_id: text [required],

        // Prochaine fenêtre de bump estimée (lastBumpAt + cooldown connu du fournisseur).
        next_bump_at: timestamp [required],
        // Vrai une fois le rappel envoyé pour cette fenêtre.
        reminded: bool [default: false],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "bump_states_guildId_fkey",
    },
    meta: {
        indexes: [
            (next_bump_at, reminded) as "bump_states_nextBumpAt_reminded_idx",
        ],
    },
}
