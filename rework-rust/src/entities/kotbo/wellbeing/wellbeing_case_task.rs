use runique::prelude::*;

// Plan d'action d'un dossier : tâches cochées au fil du suivi. Le libellé est
// chiffré et lié à son dossier, comme une note.
model! {
    WellbeingCaseTask,
    table: "wellbeing_case_tasks",
    pk: id => Pk,
    {
        case_id: Pk [required],
        label: text [required],
        assignee_id: text [nullable],
        due_at: timestamp_tz [nullable],
        done_at: timestamp_tz [nullable],
        done_by_id: text [nullable],
        created_by_id: text [required],
        created_by_name: text [required],
        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: WellbeingCase via case_id [cascade],
    },
    meta: {
        indexes: [(case_id, created_at)],
    },
}
