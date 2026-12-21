use runique::prelude::*;

// Historique d'un dossier : qui a changé quoi, et quand. Aucun contenu.
model! {
    WellbeingCaseEvent,
    table: "wellbeing_case_events",
    columns: camelCase,
    pk: id => Pk,
    {
        case_id: Pk [required],
        actor_id: text [nullable],
        actor_name: text [required],
        // CREATED | STATUS | SEVERITY | ASSIGNEE | REVIEW | NOTE | RESOURCES_SENT | REMINDER | ATTACHMENT_ADDED | ATTACHMENT_REMOVED | VIEWED | TRASHED | RESTORED | EXTENDED | EXPORTED | TASK_ADDED | TASK_DONE | TASK_REOPENED | TASK_REMOVED | PURGE_REQUESTED | CLOSED_REASON | NOTE_EDITED | REPORTER_REPLY | NETWORK_REFERENT | STAGE
        kind: text [required, column: "type"],
        from_value: text [nullable],
        to_value: text [nullable],
        created_at: timestamp [auto_now],
        // Empreinte liée à l'entrée précédente du dossier : une entrée modifiée ou
        // retirée en base casse la chaîne. Vide pour les entrées d'avant le chaînage.
        hash: text [nullable],
    },
    relations: {
        belongs_to: WellbeingCase via case_id [cascade, cascade] as "wellbeing_case_events_caseId_fkey",
    },
    meta: {
        indexes: [
            (case_id, created_at) as "wellbeing_case_events_caseId_createdAt_idx",
        ],
    },
}
