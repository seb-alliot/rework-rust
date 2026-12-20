use runique::prelude::*;

model! {
    TagAutomodEvent,
    table: "tag_automod_events",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        user_tag: text [nullable],
        tag_guild_id: text [nullable],
        tag: text [nullable],
        // JOIN | TAG_CHANGE | RESCAN | WAVE | NEW_ACCOUNT | MASS_ADOPT | IMPERSONATION | SHARED_LIST | PRESET_LIST | ALLOWLIST | ESCALATION
        trigger: text [required],
        rule_id: text [nullable],
        wave_id: text [nullable],
        action: text [required],
        // APPLIED | DRY_RUN | PENDING | RESOLVED | FAILED | SKIPPED
        status: text [required],
        detail: text [nullable],
        // Escalade programmée (statut PENDING).
        due_at: timestamp_tz [nullable],
        escalate_action: text [nullable],
        escalate_duration_min: int [nullable],
        created_at: timestamp_tz [auto_now],
    },
    meta: {
        indexes: [
            (guild_id, created_at),
            (guild_id, tag_guild_id),
            (status, due_at),
        ],
    },
}
