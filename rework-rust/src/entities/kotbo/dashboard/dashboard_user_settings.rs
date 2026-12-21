use runique::prelude::*;

model! {
    DashboardUserSettings,
    table: "dashboard_user_settings",
    columns: camelCase,
    pk: (guild_id, user_id),
    {
        guild_id: text [required],
        user_id: text [required],

        // Array of LayoutItem: [{ id, colSpan, rowSpan, visible }]
        bento_layout: json_binary [nullable],
        theme_id: text [default: "dark"],
        // Custom theme colors/settings
        custom_theme: json_binary [nullable],
        accent_color: text [default: "violet"],
        sidebar_behavior: text [default: "auto"],
        compact_mode: bool [default: false],

        // Fuseau de lecture des statistiques. Nul = suivre le fuseau du navigateur :
        // les agregats sont stockes en UTC, et les rendre tels quels annoncait a un
        // lecteur parisien un pic de 14h comme un pic de midi.
        timezone: text [nullable],

        // Ce que le lecteur a ecarte du bloc « A traiter » de l'accueil : sujets
        // masques pour de bon ou jusqu'a du nouveau, etapes de configuration
        // ignorees. Forme decrite par `HomeTodoPrefs` dans @kotbo/contracts.
        home_todo_prefs: json_binary [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "dashboard_user_settings_guildId_fkey",
    },
}
