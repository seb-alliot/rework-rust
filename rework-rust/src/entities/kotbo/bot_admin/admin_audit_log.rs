use runique::prelude::*;

// Journal des actions sensibles de la console admin globale.
model! {
    AdminAuditLog,
    table: "admin_audit_logs",
    pk: id => Pk,
    {
        actor_id: text [required],
        actor_name: text [nullable],
        // ex: "broadcast.send", "guild.leave", "shard.restart"
        action: text [required],
        target_type: text [nullable],
        target_id: text [nullable],
        summary: text [required],
        metadata: json [nullable],
        ip: text [nullable],
        // OK | FAILED
        outcome: text [default: "OK"],

        created_at: timestamp_tz [auto_now],
    },
    meta: {
        indexes: [
            (actor_id),
            (action),
            (created_at),
            (target_type, target_id),
        ],
    },
}
