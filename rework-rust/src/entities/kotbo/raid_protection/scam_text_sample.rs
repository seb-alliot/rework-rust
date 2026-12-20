use runique::prelude::*;

// Textes d'arnaque (normalisés) vus dans le honeypot. L'empreinte sert à
// reconnaître un copier-coller ; l'échantillon et les signaux alimentent le jeu
// de données pour affiner les heuristiques.
model! {
    ScamTextSample,
    table: "scam_text_samples",
    pk: id => Pk,
    {
        // null = empreinte globale
        guild_id: text [nullable],

        // SHA-256 du texte normalisé
        fingerprint: text [required],
        // texte normalisé, tronqué
        sample: text [required],
        // signaux heuristiques déclenchés (giveaway, crypto_casino…)
        signals: json [default: "[]"],
        // domaines trouvés dans le message
        domains: json [default: "[]"],
        // HONEYPOT | MANUAL | PROMOTED | OCR
        source: text [default: "HONEYPOT"],
        hits: int [default: 1],

        first_seen_at: timestamp_tz [auto_now],
        last_seen_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, fingerprint)],
        indexes: [(fingerprint)],
    },
}
