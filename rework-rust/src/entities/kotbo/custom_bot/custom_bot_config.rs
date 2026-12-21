use runique::prelude::*;

model! {
    CustomBotConfig,
    table: "custom_bot_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    enums: {
        BotStatusType as "BotStatusType": [
            Online = "ONLINE",
            Idle = "IDLE",
            Dnd = "DND",
            Invisible = "INVISIBLE",
        ],
        BotActivityType as "BotActivityType": [
            None = "NONE",
            Playing = "PLAYING",
            Streaming = "STREAMING",
            Listening = "LISTENING",
            Watching = "WATCHING",
            Competing = "COMPETING",
        ],
    },
    {
        enabled: bool [default: false],

        // Discord Bot Application credentials
        bot_token: text [nullable],
        bot_client_id: text [nullable],
        bot_client_secret: text [nullable],

        // Bot profile customization
        // Nom custom du bot
        bot_name: text [nullable],
        // URL de l'avatar
        bot_avatar_url: text [nullable],
        // URL de la bannière
        bot_banner_url: text [nullable],
        // Bio du bot (max 190 chars)
        bot_bio: text [nullable],

        // Status & Activity
        bot_status: choice [enum(BotStatusType), default: "ONLINE"],
        activity_type: choice [enum(BotActivityType), default: "NONE"],
        // Texte d'activité (ex: "/help")
        activity_text: text [nullable],
        // URL pour le type STREAMING
        activity_url: text [nullable],

        // Dashboard sur le domaine du serveur : nom d'hôte seul (ex. "panel.monserveur.fr").
        // Servi par Traefik une fois les DNS vérifiés, connexion via botClientId/botClientSecret.
        custom_dashboard_url: text [nullable, unique],
        custom_domain_verified_at: timestamp [nullable],
        // Dashboard fermé ailleurs que sur ce domaine (admins Kotbo exceptés).
        custom_domain_only: bool [default: false],

        // Runtime state (géré par le système)
        is_running: bool [default: false],
        last_started_at: timestamp [nullable],
        last_error: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "custom_bot_configs_guildId_fkey",
    },
}
