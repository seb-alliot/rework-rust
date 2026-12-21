use runique::prelude::*;

// Trace nœud par nœud, qui alimente le rejeu visuel du dashboard : chaque étape
// conserve les valeurs entrées et sorties pour afficher ce qui a circulé sur
// chaque fil.
model! {
    WorkflowExecutionStep,
    table: "workflow_execution_steps",
    columns: camelCase,
    pk: id => Pk,
    {
        execution_id: Pk [required],

        // Rang d'exécution, pour rejouer le parcours dans l'ordre
        order: int [required],
        node_id: text [required],
        node_type: text [required],

        // OK | ERROR | SKIPPED
        status: text [default: "OK"],

        inputs: json_binary [nullable],
        outputs: json_binary [nullable],
        error: text [nullable],

        duration_ms: int [default: 0],
        started_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: WorkflowExecution via execution_id [cascade, cascade] as "workflow_execution_steps_executionId_fkey",
    },
    meta: {
        indexes: [
            (execution_id, order) as "workflow_execution_steps_executionId_order_idx",
        ],
    },
}
