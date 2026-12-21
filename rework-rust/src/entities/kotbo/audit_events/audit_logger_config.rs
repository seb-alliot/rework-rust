use runique::prelude::*;

model! {
    AuditLoggerConfig,
    table: "audit_logger_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        enabled: bool [default: false],

        // Durée de conservation des événements, en jours. 0 = conservation illimitée.
        retention_days: int [default: 90],

        // Catégories capturées, activables indépendamment
        capture_messages: bool [default: true],
        capture_members: bool [default: true],
        capture_roles: bool [default: true],
        capture_channels: bool [default: true],

        // Bruit à exclure : salons de logs, bots de service, comptes techniques
        ignored_channel_ids: array(text) [nullable, default: []],
        ignored_user_ids: array(text) [nullable, default: []],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "audit_logger_configs_guildId_fkey",
    },
}
