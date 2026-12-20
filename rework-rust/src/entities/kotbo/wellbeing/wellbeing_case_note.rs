use runique::prelude::*;

model! {
    WellbeingCaseNote,
    table: "wellbeing_case_notes",
    pk: id => Pk,
    {
        case_id: Pk [required],
        author_id: text [required],
        author_name: text [required],
        content: text [required],
        created_at: timestamp_tz [auto_now],
        // Correction par l'auteur : la première version reste lisible, chiffrée comme la note.
        original_content: text [nullable],
        edited_at: timestamp_tz [nullable],
    },
    relations: {
        belongs_to: WellbeingCase via case_id [cascade],
    },
    meta: {
        indexes: [(case_id, created_at)],
    },
}
