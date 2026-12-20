use runique::prelude::*;

// Jusqu'où le balayage des déclencheurs d'ancienneté et d'inactivité est
// allé : chaque passage prend les seuils tombés depuis, ni plus ni moins.
model! {
    WorkflowSweep,
    table: "workflow_sweeps",
    pk: id => Pk,
    {
        workflow_id: Pk [required, unique],
        swept_until: timestamp_tz [required],
    },
    relations: {
        belongs_to: Workflow via workflow_id [cascade],
    },
}
