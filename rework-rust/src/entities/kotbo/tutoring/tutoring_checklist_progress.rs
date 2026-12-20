use runique::prelude::*;

model! {
    TutoringChecklistProgress,
    table: "tutoring_checklist_progress",
    pk: id => Pk,
    enums: {
        TutoringItemState: [
            Unchecked = "UNCHECKED",
            Known = "KNOWN",
            Acquired = "ACQUIRED",
        ],
    },
    {
        period_id: Pk [required],
        item_id: Pk [required],
        state: choice [enum(TutoringItemState), default: "UNCHECKED"],
        completed_at: timestamp_tz [nullable],
        // Tutor who checked it
        completed_by_user_id: text [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: TestingPeriod via period_id [cascade],
        belongs_to: TutoringItem via item_id [cascade],
    },
    meta: {
        unique_together: [(period_id, item_id)],
    },
}
