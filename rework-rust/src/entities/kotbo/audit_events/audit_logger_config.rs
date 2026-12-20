use runique::prelude::*;

model! {
    AuditLoggerConfig,
    table: "audit_logger_configs",
    pk: id => Pk,
    {
        guild_id: text [required, unique],

        enabled: bool [default: false],

        // Durée de conservation des événements, en jours. 0 = conservation illimitée.
        retention_days: int [default: 90],

        // Catégories capturées, activables indépendamment
        capture_messages: bool [default: true],
        capture_members: bool [default: true],
        capture_roles: bool [default: true],
        capture_channels: bool [default: true],

        // Bruit à exclure : salons de logs, bots de service, comptes techniques
        ignored_channel_ids: json [default: "[]"],
        ignored_user_ids: json [default: "[]"],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
}
