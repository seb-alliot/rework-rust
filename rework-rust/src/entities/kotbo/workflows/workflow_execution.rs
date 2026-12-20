use runique::prelude::*;

model! {
    WorkflowExecution,
    table: "workflow_executions",
    pk: id => Pk,
    {
        workflow_id: Pk [required],
        guild_id: text [required],

        // RUNNING | WAITING (nœud Delay) | COMPLETED | FAILED | CANCELLED
        status: text [default: "RUNNING"],

        // Payload de l'événement déclencheur, conservé pour rejouer l'exécution
        trigger_payload: json [nullable],

        // Valeurs mémorisées des ports de données, indispensables pour reprendre
        // après un Delay sans réévaluer un contexte Discord qui a pu changer.
        context: json [nullable],

        // Position courante lors d'une suspension
        current_node_id: text [nullable],
        // Pile des boucles ForEach en cours : [{ nodeId, index, items }]
        loop_stack: json [nullable],

        // Échéance de reprise pour un nœud Delay (WAITING), ou fin du bail d'une
        // exécution reprise (RUNNING) au-delà de laquelle elle est réputée
        // interrompue ; null sinon
        resume_at: timestamp_tz [nullable],

        // Consommation du budget, pour diagnostiquer une exécution interrompue
        node_visits: int [default: 0],
        iterations: int [default: 0],

        error: text [nullable],

        started_at: timestamp_tz [auto_now],
        completed_at: timestamp_tz [nullable],

        // Sert au cron de reprise : ne remonter que les exécutions arrivées à échéance
    },
    relations: {
        belongs_to: Workflow via workflow_id [cascade],
        belongs_to: Guild via guild_id [cascade],
        has_many: WorkflowExecutionStep via execution_id as steps,
    },
    meta: {
        indexes: [
            (workflow_id, started_at),
            (guild_id, started_at),
            (status, resume_at),
        ],
    },
}
