use runique::prelude::*;

model! {
    Workflow,
    table: "workflows",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],

        name: text [required],
        description: text [nullable],
        enabled: bool [default: false],

        // Événement du bus qui déclenche ce workflow, extrait du nœud déclencheur à
        // l'enregistrement. Dupliqué hors du JSON pour retrouver en une requête les
        // workflows concernés par un événement.
        trigger_event: text [required],
        trigger_type: text [required],

        // { nodes: [...], edges: [...] } - voir @kotbo/shared
        graph: json_binary [required],

        created_by_id: text [nullable],

        // ── Statistiques d'exécution ───────────────────────────────────────────────
        run_count: int [default: 0],
        success_count: int [default: 0],
        failure_count: int [default: 0],
        last_run_at: timestamp [nullable],
        last_error: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "workflows_guildId_fkey",
        has_many: WorkflowExecution via workflow_id as executions,
        has_many: WorkflowMemberRun via workflow_id as member_runs,
        has_many: WorkflowCooldown via workflow_id as cooldowns,
        has_many: WorkflowKeptMessage via workflow_id as kept_messages,
        has_one: WorkflowSweep via workflow_id as sweep,
    },
    meta: {
        indexes: [
            (guild_id, enabled) as "workflows_guildId_enabled_idx",
            (guild_id, trigger_event, enabled) as "workflows_guildId_triggerEvent_enabled_idx",
        ],
    },
}
