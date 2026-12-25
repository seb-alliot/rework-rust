use runique::prelude::*;

// Plan d'action d'un dossier : tâches cochées au fil du suivi. Le libellé est
// chiffré et lié à son dossier, comme une note.
model! {
    WellbeingCaseTask,
    table: "wellbeing_case_tasks",
    columns: camelCase,
    pk: id => Pk,
    {
        case_id: Pk [required],
        label: text [required],
        assignee_id: text [nullable],
        due_at: timestamp [nullable],
        done_at: timestamp [nullable],
        done_by_id: text [nullable],
        created_by_id: text [required],
        created_by_name: text [required],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: WellbeingCase via case_id [cascade, cascade] as "wellbeing_case_tasks_caseId_fkey",
    },
    meta: {
        indexes: [
            (case_id, created_at) as "wellbeing_case_tasks_caseId_createdAt_idx",
        ],
    },
}
