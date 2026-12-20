use runique::prelude::*;

// Message scénarisé envoyé via webhook dans le thread de bienvenue
model! {
    WelcomeThreadStep,
    table: "welcome_thread_steps",
    pk: id => Pk,
    {
        guild_id: text [required],
        order: int [default: 0],

        content: text [required],
        // Nom du webhook pour ce message (null = persona par défaut)
        name: text [nullable],
        // Avatar du webhook pour ce message (null = persona par défaut)
        avatar_url: text [nullable],
        // Intervalle avant l'envoi (pendant lequel le typing est visible)
        delay_ms: int [default: 3000],

        config_id: Pk [required],
    },
    relations: {
        belongs_to: WelcomeThreadConfig via config_id [cascade],
    },
    meta: {
        indexes: [(guild_id, order)],
    },
}
