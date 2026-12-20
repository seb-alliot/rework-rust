use runique::prelude::*;

// Fil ouvert par une configuration : retrouve l'auteur du message d'origine
// pour la commande de renommage, et la règle qui s'applique.
model! {
    AutoThreadCreated,
    table: "auto_thread_created",
    pk: thread_id => Pk,
    {
        guild_id: text [required],
        config_id: Pk [required],
        author_id: text [required],
        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: AutoThreadConfig via config_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id),
            (config_id),
        ],
    },
}
