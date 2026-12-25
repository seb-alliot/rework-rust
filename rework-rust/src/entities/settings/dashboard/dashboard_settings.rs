use runique::prelude::*;

model! {
    DashboardSettings,
    table: "dashboard_settings",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        email: text [default: ""],
        email_enabled: bool [default: false],
        cloud_backup: bool [default: true],
        debug_log: bool [default: false],
        kill_switch_enabled: bool [default: false],
        severity_by_module: json_binary [nullable],
        command_restrictions: json_binary [nullable],
        sidebar_favorites: array(text) [nullable, default: []],
        message_template: text [default: "🔔 {titre}\n\n{resume}\n\nSource: {source}\nAuteur: {auteur}\n\nPublié automatiquement par Kotbo."],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "dashboard_settings_guildId_fkey",
    },
}
