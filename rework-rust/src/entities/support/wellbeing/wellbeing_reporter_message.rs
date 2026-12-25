use runique::prelude::*;

// Échanges anonymes avec l'auteur d'un signalement, lus et écrits par lui avec
// son code de suivi. Le contenu est chiffré et lié au serveur, comme le dossier.
model! {
    WellbeingReporterMessage,
    table: "wellbeing_reporter_messages",
    columns: camelCase,
    pk: id => Pk,
    {
        case_id: Pk [required],
        from_reporter: bool,
        content: text [required],
        // Membre de la cellule qui a écrit ; vide pour le signaleur, jamais connu.
        author_id: text [nullable],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: WellbeingCase via case_id [cascade, cascade] as "wellbeing_reporter_messages_caseId_fkey",
    },
    meta: {
        indexes: [
            (case_id, created_at) as "wellbeing_reporter_messages_caseId_createdAt_idx",
        ],
    },
}
