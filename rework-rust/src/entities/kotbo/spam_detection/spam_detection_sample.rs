use runique::prelude::*;

// Une évaluation de message par le moteur. Alimente le mode shadow, la
// calibration des seuils et la boucle d'apprentissage.
model! {
    SpamDetectionSample,
    table: "spam_detection_samples",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        channel_id: text [required],
        message_id: text [nullable],

        score: int [required],
        // Action réellement appliquée : NONE | LOG | DELETE | TIMEOUT | BAN
        action: text [default: "NONE"],
        // true si l'évaluation a eu lieu en mode shadow (aucune action réelle).
        shadow: bool [default: false],

        // Vecteur de features { signalType: score } + métadonnées de contexte.
        features: json [required],
        // Extrait du message, tronqué. Sert au staff pour trancher un faux positif.
        content_preview: text [nullable],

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
            (guild_id, created_at),
            (guild_id, label),
            (guild_id, user_id, created_at),
        ],
    },
}
