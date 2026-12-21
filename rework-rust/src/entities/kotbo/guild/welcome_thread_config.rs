use runique::prelude::*;

// ── Accueil personnalisé : thread de bienvenue scénarisé ──────────
model! {
    WelcomeThreadConfig,
    table: "welcome_thread_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        enabled: bool [default: false],
        // Salon bienvenue où les threads sont créés
        channel_id: text [nullable],

        thread_name_template: text [default: "👋 Bienvenue {username} !"],
        // "public" | "private"
        thread_mode: text [default: "public"],
        // 60 | 1440 | 4320 | 10080
        auto_archive_minutes: int [default: 1440],
        // Indicateur "est en train d'écrire" avant chaque message
        typing_enabled: bool [default: true],

        // Purge des threads d'accueil laissés sans activité : sans ça ils s'accumulent
        // indéfiniment dans le salon (l'archivage Discord ne supprime rien).
        inactivity_delete_enabled: bool [default: true],
        inactivity_delete_hours: int [default: 48],

        // Persona webhook par défaut (surchargeable message par message)
        webhook_name: text [default: "Kotbo"],
        webhook_avatar_url: text [nullable],

        // Embed d'accueil final avec menu de présentation du serveur
        menu_enabled: bool [default: true],
        // "buttons" | "select"
        menu_style: text [default: "buttons"],
        menu_placeholder: text [default: "Découvrir le serveur..."],
        embed_title: text [default: "Bienvenue sur {server} !"],
        embed_description: text [default: "Explore les sections ci-dessous pour découvrir le serveur. 👇"],
        embed_color: text [default: "#5865F2"],
        embed_image_url: text [nullable],
        embed_thumbnail_url: text [nullable],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "welcome_thread_configs_guildId_fkey",
        has_many: WelcomeThreadStep via guild_id as steps,
        has_many: WelcomeMenuPage via guild_id as pages,
        has_many: WelcomeThreadCreated via guild_id as threads,
    },
}
