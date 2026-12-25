use runique::prelude::*;

// Fil ouvert par une configuration : retrouve l'auteur du message d'origine
// pour la commande de renommage, et la règle qui s'applique.
model! {
    AutoThreadCreated,
    table: "auto_thread_created",
    columns: camelCase,
    pk: thread_id => Pk,
    {
        guild_id: text [required],
        config_id: Pk [required],
        author_id: text [required],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: AutoThreadConfig via config_id [cascade, cascade] as "auto_thread_created_configId_fkey",
    },
    meta: {
        indexes: [
            (guild_id) as "auto_thread_created_guildId_idx",
            (config_id) as "auto_thread_created_configId_idx",
        ],
    },
}
