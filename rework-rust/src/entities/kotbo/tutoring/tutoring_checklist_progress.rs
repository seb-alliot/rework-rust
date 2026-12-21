use runique::prelude::*;

model! {
    TutoringChecklistProgress,
    table: "tutoring_checklist_progress",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        TutoringItemState as "TutoringItemState": [
            Unchecked = "UNCHECKED",
            Known = "KNOWN",
            Acquired = "ACQUIRED",
        ],
    },
    {
        period_id: Pk [required, column: "testingPeriodId"],
        item_id: Pk [required],
        state: choice [enum(TutoringItemState), default: "UNCHECKED"],
        completed_at: timestamp [nullable],
        // Tutor who checked it
        completed_by_user_id: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: TestingPeriod via period_id [cascade, cascade] as "tutoring_checklist_progress_testingPeriodId_fkey",
        belongs_to: TutoringItem via item_id [cascade, cascade] as "tutoring_checklist_progress_itemId_fkey",
    },
    meta: {
        unique_together: [
            (period_id, item_id) as "tutoring_checklist_progress_testingPeriodId_itemId_key",
        ],
    },
}
