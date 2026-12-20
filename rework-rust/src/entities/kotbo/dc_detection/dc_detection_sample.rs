use runique::prelude::*;

// Échantillon labellisé pour la boucle d'apprentissage.
// Chaque détection enregistre son vecteur de features ; la décision staff
// (lier = vrai positif, faux positif) fournit le label pour recalibrer les poids.
model! {
    DcDetectionSample,
    table: "dc_detection_samples",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        // Le compte suspecté principal (paire analysée)
        alt_user_id: text [nullable],

        // Score final calculé au moment de la détection (0-100)
        score: int [required],
        // Vecteur de features { signalType: score, ... } + métadonnées
        features: json [required],

        // null = en attente de décision staff, sinon TRUE_POSITIVE | FALSE_POSITIVE
        label: text [nullable],
        decided_by_user_id: text [nullable],
        decided_at: timestamp_tz [nullable],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, user_id),
            (guild_id, label),
            (guild_id, created_at),
        ],
    },
}
