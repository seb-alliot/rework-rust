use runique::prelude::*;

// Document Google Drive joint à un dossier. Seul le lien est gardé, chiffré
// avec son nom (wellbeingCrypto) ; le fichier reste chez Google.
model! {
    WellbeingCaseAttachment,
    table: "wellbeing_case_attachments",
    columns: camelCase,
    pk: id => Pk,
    {
        case_id: Pk [required],
        label: text [required],
        url: text [required],
        added_by_id: text [required],
        added_by_name: text [required],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: WellbeingCase via case_id [cascade, cascade] as "wellbeing_case_attachments_caseId_fkey",
    },
    meta: {
        indexes: [
            (case_id, created_at) as "wellbeing_case_attachments_caseId_createdAt_idx",
        ],
    },
}
