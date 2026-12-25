use runique::prelude::*;

// Journal des actions sensibles de la console admin globale.
model! {
    AdminAuditLog,
    table: "admin_audit_logs",
    columns: camelCase,
    pk: id => Pk,
    {
        actor_id: text [required],
        actor_name: text [nullable],
        // ex: "broadcast.send", "guild.leave", "shard.restart"
        action: text [required],
        target_type: text [nullable],
        target_id: text [nullable],
        summary: text [required],
        metadata: json_binary [nullable],
        ip: text [nullable],
        // OK | FAILED
        outcome: text [default: "OK"],

        created_at: timestamp [auto_now],
    },
    meta: {
        indexes: [
            (actor_id) as "admin_audit_logs_actorId_idx",
            (action) as "admin_audit_logs_action_idx",
            (created_at) as "admin_audit_logs_createdAt_idx",
            (target_type, target_id) as "admin_audit_logs_targetType_targetId_idx",
        ],
    },
}
