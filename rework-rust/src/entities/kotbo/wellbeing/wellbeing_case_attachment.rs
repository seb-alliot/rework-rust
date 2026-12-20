use runique::prelude::*;

// Document Google Drive joint à un dossier. Seul le lien est gardé, chiffré
// avec son nom (wellbeingCrypto) ; le fichier reste chez Google.
model! {
    WellbeingCaseAttachment,
    table: "wellbeing_case_attachments",
    pk: id => Pk,
    {
        case_id: Pk [required],
        label: text [required],
        url: text [required],
        added_by_id: text [required],
        added_by_name: text [required],
        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: WellbeingCase via case_id [cascade],
    },
    meta: {
        indexes: [(case_id, created_at)],
    },
}
