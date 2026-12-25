use runique::prelude::*;

model! {
    WhiteLabelInstance,
    table: "whitelabel_instances",
    columns: camelCase,
    pk: id => Pk,
    {
        // identifiant URL-friendly (ex: "ma-commu")
        slug: text [required, unique],
        // Nom affiché (ex: "Ma Communauté Bot")
        name: text [required],
        enabled: bool [default: true],

        // Discord Application credentials
        // Bot token pour cette instance
        discord_token: text [required],
        // Client ID de l'app Discord
        discord_client_id: text [required],
        // Client secret pour OAuth
        discord_client_secret: text [required],
        // Override du redirect URI OAuth
        discord_redirect_uri: text [nullable],

        // Dashboard / Branding
        // URL custom du dashboard (ex: "https://panel.macommu.fr")
        dashboard_url: text [nullable],
        // Origin calculé depuis dashboardUrl
        dashboard_origin: text [nullable],
        // Port API custom (null = auto-assigné au premier chargement, puis figé ici)
        api_port: int [nullable],

        // Branding
        // Nom affiché dans le dashboard (fallback: name)
        brand_name: text [nullable],
        // Couleur primaire
        brand_color: text [default: "#5865F2"],
        // URL du logo
        brand_logo_url: text [nullable],
        // URL du favicon
        brand_favicon_url: text [nullable],
        // Texte custom en footer
        brand_footer_text: text [nullable],

        // Security
        // Secret JWT isolé (null = généré au boot)
        jwt_secret: text [nullable],
        // Discord user ID du propriétaire
        owner_id: text [required],

        // Limits
        // Nombre max de guilds pour cette instance
        max_guilds: int [default: 1],

        // Relations

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        has_many: Guild via instance_id as guilds,
    },
    meta: {
        indexes: [
            (slug) as "whitelabel_instances_slug_idx",
            (owner_id) as "whitelabel_instances_ownerId_idx",
            (enabled) as "whitelabel_instances_enabled_idx",
        ],
    },
}
