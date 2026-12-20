use runique::prelude::*;

// Fil ouvert par un panneau : son propriétaire, ses membres de confiance et
// ses bannis. `closedAt` est posé quand le fil est fermé ou disparu, ce qui
// libère la limite de fils ouverts par membre.
model! {
    PanelThread,
    table: "panel_threads",
    pk: thread_id => Pk,
    {
        guild_id: text [required],
        panel_id: Pk [required],
        // Identifiant du bouton dans `ThreadPanel.buttons`.
        button_id: text [required],
        parent_id: text [required],
        owner_id: text [required],

        trusted_ids: json [default: "[]"],
        banned_ids: json [default: "[]"],
        // Annonce publique d'un fil privé ouvert aux demandes d'accès.
        announce_message_id: text [nullable],

        closed_at: timestamp_tz [nullable],
        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: ThreadPanel via panel_id [cascade],
    },
    meta: {
        indexes: [
            (panel_id, button_id, owner_id),
            (guild_id),
        ],
    },
}
