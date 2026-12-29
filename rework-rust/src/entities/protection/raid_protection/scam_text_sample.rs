use runique::prelude::*;

// Textes d'arnaque (normalisés) vus dans le honeypot. L'empreinte sert à
// reconnaître un copier-coller ; l'échantillon et les signaux alimentent le jeu
// de données pour affiner les heuristiques.
model! {
    ScamTextSample,
    table: "scam_text_samples",
    columns: camelCase,
    pk: id => Pk,
    {
        // null = empreinte globale
        guild_id: text [nullable],

        // SHA-256 du texte normalisé
        fingerprint: text [required],
        // texte normalisé, tronqué
        sample: text [required],
        // signaux heuristiques déclenchés (giveaway, crypto_casino…)
        signals: array(text) [nullable, default: []],
        // domaines trouvés dans le message
        domains: array(text) [nullable, default: []],
        // HONEYPOT | MANUAL | PROMOTED | OCR
        source: text [default: "HONEYPOT"],
        hits: int [default: 1],

        first_seen_at: timestamp [auto_now],
        last_seen_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "scam_text_samples_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, fingerprint) as "scam_text_samples_guildId_fingerprint_key",
            // Two empty servers are different to a unique index: this one covers
            // the lines of every server.
            (fingerprint) where (guild_id isnull) as "scam_text_samples_global_fingerprint_key",
        ],
        indexes: [
            (fingerprint) as "scam_text_samples_fingerprint_idx",
        ],
    },
}
