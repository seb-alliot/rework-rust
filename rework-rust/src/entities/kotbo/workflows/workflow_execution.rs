use runique::prelude::*;

model! {
    WorkflowExecution,
    table: "workflow_executions",
    columns: camelCase,
    pk: id => Pk,
    {
        workflow_id: Pk [required],
        guild_id: text [required],

        // RUNNING | WAITING (nœud Delay) | COMPLETED | FAILED | CANCELLED
        status: text [default: "RUNNING"],

        // Payload de l'événement déclencheur, conservé pour rejouer l'exécution
        trigger_payload: json_binary [nullable],

        // Valeurs mémorisées des ports de données, indispensables pour reprendre
        // après un Delay sans réévaluer un contexte Discord qui a pu changer.
        context: json_binary [nullable],

        // Position courante lors d'une suspension
        current_node_id: text [nullable],
        // Pile des boucles ForEach en cours : [{ nodeId, index, items }]
        loop_stack: json_binary [nullable],

        // Échéance de reprise pour un nœud Delay (WAITING), ou fin du bail d'une
        // exécution reprise (RUNNING) au-delà de laquelle elle est réputée
        // interrompue ; null sinon
        resume_at: timestamp [nullable],

        // Consommation du budget, pour diagnostiquer une exécution interrompue
        node_visits: int [default: 0],
        iterations: int [default: 0],

        error: text [nullable],

        started_at: timestamp [auto_now],
        completed_at: timestamp [nullable],

        // Sert au cron de reprise : ne remonter que les exécutions arrivées à échéance
    },
    relations: {
        belongs_to: Workflow via workflow_id [cascade, cascade] as "workflow_executions_workflowId_fkey",
        belongs_to: Guild via guild_id [cascade, cascade] as "workflow_executions_guildId_fkey",
        has_many: WorkflowExecutionStep via execution_id as steps,
    },
    meta: {
        indexes: [
            (workflow_id, started_at) as "workflow_executions_workflowId_startedAt_idx",
            (guild_id, started_at) as "workflow_executions_guildId_startedAt_idx",
            (status, resume_at) as "workflow_executions_status_resumeAt_idx",
        ],
    },
}
