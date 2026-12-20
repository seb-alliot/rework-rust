use runique::prelude::*;

// Thread d'accueil ouvert par le bot à l'arrivée d'un membre : la purge des threads
// inactifs ne supprime que ceux-là, pas ses autres threads du salon (tickets...).
model! {
    WelcomeThreadCreated,
    table: "welcome_threads_created",
    pk: thread_id => Pk,
    {
        guild_id: text [required],
        created_at: timestamp_tz [auto_now],

        config_id: Pk [required],
    },
    relations: {
        belongs_to: WelcomeThreadConfig via config_id [cascade],
    },
    meta: {
        indexes: [(guild_id)],
    },
}
