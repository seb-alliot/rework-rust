use runique::prelude::*;

model! {
    WelcomeConfig,
    table: "welcome_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        welcome_enabled: bool [default: false],
        welcome_channel_id: text [nullable],
        welcome_message: text [default: "Bienvenue {user} sur notre serveur ! 🎉"],
        welcome_image_enabled: bool [default: false],
        welcome_image_url: text [nullable],
        // TEXT | EMBED | V2
        welcome_layout: text [default: "TEXT"],
        // KOTBO | LIGHT | DARK | CUSTOM (`welcomeCardColor`)
        welcome_card_background: text [default: "KOTBO"],
        welcome_card_color: text [nullable],
        // One is drawn at random, along with `welcomeMessage`.
        welcome_extra_messages: array(text) [nullable, default: []],
        // false: the member is named without being notified.
        welcome_ping_member: bool [default: true],
        // Link buttons: [{ label, url, emoji }], 5 at most.
        welcome_buttons: json_binary [default: "[]"],
        // Deletes the welcome message if the member leaves within 24 hours.
        welcome_delete_on_leave: bool [default: false],

        leave_enabled: bool [default: false],
        leave_channel_id: text [nullable],
        leave_message: text [default: "Au revoir {user}... 😢"],
        leave_image_enabled: bool [default: false],
        leave_image_url: text [nullable],

        // Drawings of the card editor; null = the usual card.
        welcome_card_design: json_binary [nullable],
        boost_card_design: json_binary [nullable],
        leave_card_design: json_binary [nullable],

        // Custom Boost Announcement
        boost_enabled: bool [default: false],
        boost_channel_id: text [nullable],
        boost_message: text [default: "Merci pour ton boost {user} ! 🚀"],
        boost_image_enabled: bool [default: false],
        boost_image_url: text [nullable],

        // Auto Role
        join_role_id: text [nullable],

        // ── Auto-rôle « tag du serveur » ───────────────────────────────────────────
        // Basé sur l'API officielle (user.primary_guild) : le tag identitaire que le
        // membre affiche à côté de son pseudo, pas un motif cherché dans le pseudo.
        tag_auto_role_enabled: bool [default: false],
        tag_auto_role_id: text [nullable],

        // ── Auto-rôle « mot-clé dans la présence » ─────────────────────────────────
        // Scanne le statut personnalisé et/ou le texte de l'activité en cours à la
        // recherche d'un mot-clé (ex. « .gg/kotbo »). Le rôle attribué peut être le
        // même que celui du tag (statusScanRoleId nul) ou un rôle distinct.
        status_scan_enabled: bool [default: false],
        status_scan_keyword: text [default: ""],
        status_scan_role_id: text [nullable],
        // STATUS = statut personnalisé | ACTIVITY = texte de l'activité | BOTH = les deux
        status_scan_scope: text [default: "STATUS"],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "welcome_configs_guildId_fkey",
    },
}
