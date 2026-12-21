use runique::prelude::*;

// Note d'une fiche, chiffrée et liée à sa fiche, avec sa propre échéance.
model! {
    WellbeingProfileNote,
    table: "wellbeing_profile_notes",
    columns: camelCase,
    pk: id => Pk,
    {
        profile_id: Pk [required],
        author_id: text [required],
        author_name: text [required],
        content: text [required],
        expires_at: timestamp [required],
        // Santé, vie privée : la note ne vit que 3 mois et reste masquée jusqu'à un clic.
        sensitive: bool [default: false],
        // Annonce de l'effacement, une semaine avant ; vidée par une prolongation.
        purge_warned_at: timestamp [nullable],
        // Dernière prolongation et son motif (chiffré comme la note).
        extended_at: timestamp [nullable],
        extended_by_id: text [nullable],
        extended_by_name: text [nullable],
        extended_reason: text [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: WellbeingProfile via profile_id [cascade, cascade] as "wellbeing_profile_notes_profileId_fkey",
    },
    meta: {
        indexes: [
            (profile_id, created_at) as "wellbeing_profile_notes_profileId_createdAt_idx",
            (expires_at) as "wellbeing_profile_notes_expiresAt_idx",
        ],
    },
}
