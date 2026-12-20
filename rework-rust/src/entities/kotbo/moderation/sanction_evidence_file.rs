use runique::prelude::*;

// Fichiers de preuve uploadés directement (captures d'écran, PDF, courtes vidéos)
// pour les rapports de sanction. Les octets sont stockés en base (comme les
// transcriptions HTML de `Transcript`) car le volume est strictement plafonné
// côté application (taille/fichier, nombre/sanction, quota cumulé/serveur).
model! {
    SanctionEvidenceFile,
    table: "sanction_evidence_files",
    pk: id => Pk,
    {
        guild_id: text [required],
        sanction_id: Pk [nullable],

        file_name: text [required],
        mime_type: text [required],
        size: int [required],
        data: blob [required],

        uploaded_by_user_id: text [required],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        belongs_to: Sanction via sanction_id [set_null],
    },
    meta: {
        indexes: [
            (guild_id, sanction_id),
            (guild_id, created_at),
        ],
    },
}
