use runique::prelude::*;

// Jusqu'où le balayage des déclencheurs d'ancienneté et d'inactivité est
// allé : chaque passage prend les seuils tombés depuis, ni plus ni moins.
model! {
    WorkflowSweep,
    table: "workflow_sweeps",
    columns: camelCase,
    pk: workflow_id => Pk,
    {
        swept_until: timestamp [required],
    },
    relations: {
        belongs_to: Workflow via workflow_id [cascade, cascade] as "workflow_sweeps_workflowId_fkey",
    },
}
