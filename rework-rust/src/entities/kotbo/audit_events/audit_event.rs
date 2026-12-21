use runique::prelude::*;

model! {
    AuditEvent,
    table: "audit_events",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],

        // MESSAGE_UPDATE | MEMBER_UPDATE | ROLE_UPDATE | CHANNEL_UPDATE | CHANNEL_PERMISSIONS_UPDATE
        event_type: text [required],

        // Entité modifiée
        // MESSAGE | MEMBER | ROLE | CHANNEL
        target_type: text [required],
        target_id: text [required],
        target_name: text [nullable],

        // Auteur du changement, résolu via l'audit log Discord quand il est accessible.
        // Null quand Discord ne l'expose pas (édition d'un message par son auteur, par exemple).
        executor_id: text [nullable],
        executor_name: text [nullable],

        // Contexte de localisation
        channel_id: text [nullable],
        channel_name: text [nullable],

        // États structurés complets, tels que capturés
        before: json_binary [nullable],
        after: json_binary [nullable],

        // Différences pré-calculées à la capture :
        // [{ field, label, kind: 'added'|'removed'|'modified', before, after, added?, removed? }]
        // Stockées pour que le dashboard n'ait rien à recalculer au chargement.
        changes: json_binary [required],

        // Noms des champs modifiés, dupliqués hors du JSON pour filtrer en SQL
        changed_fields: array(text) [nullable, default: []],

        reason: text [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "audit_events_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, created_at) as "audit_events_guildId_createdAt_idx",
            (guild_id, event_type, created_at) as "audit_events_guildId_eventType_createdAt_idx",
            (guild_id, executor_id, created_at) as "audit_events_guildId_executorId_createdAt_idx",
            (guild_id, target_id) as "audit_events_guildId_targetId_idx",
            (guild_id, channel_id, created_at) as "audit_events_guildId_channelId_createdAt_idx",
        ],
    },
}
