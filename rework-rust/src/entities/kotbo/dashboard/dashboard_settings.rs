use runique::prelude::*;

model! {
    DashboardSettings,
    table: "dashboard_settings",
    pk: id => Pk,
    {
        guild_id: text [required, unique],

        email: text [default: ""],
        email_enabled: bool [default: false],
        cloud_backup: bool [default: true],
        debug_log: bool [default: false],
        kill_switch_enabled: bool [default: false],
        severity_by_module: json [nullable],
        command_restrictions: json [nullable],
        sidebar_favorites: json [default: "[]"],
        message_template: text [default: "🔔 {titre}\n\n{resume}\n\nSource: {source}\nAuteur: {auteur}\n\nPublié automatiquement par Kotbo."],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
}
