use runique::prelude::*;

// Thread d'accueil ouvert par le bot à l'arrivée d'un membre : la purge des threads
// inactifs ne supprime que ceux-là, pas ses autres threads du salon (tickets...).
model! {
    WelcomeThreadCreated,
    table: "welcome_threads_created",
    columns: camelCase,
    pk: thread_id => Pk,
    {
        guild_id: text [required],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: WelcomeThreadConfig via guild_id [cascade, cascade] as "welcome_threads_created_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id) as "welcome_threads_created_guildId_idx",
        ],
    },
}
