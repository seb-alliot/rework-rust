use runique::prelude::*;

// Domaines vus dans des messages piégés par le honeypot. Une ligne locale
// (guildId renseigné) devient une ligne globale (guildId null) quand le domaine
// a été vu sur assez de serveurs distincts : un seul honeypot mal configuré ne
// peut donc pas bloquer un domaine légitime pour tout le monde.
model! {
    ScamDomain,
    table: "scam_domains",
    columns: camelCase,
    pk: id => Pk,
    {
        // null = domaine global (partagé entre tous les serveurs)
        guild_id: text [nullable],

        // en minuscules, sans schéma ni chemin
        domain: text [required],
        // HONEYPOT | MANUAL | PROMOTED | OCR
        source: text [default: "HONEYPOT"],
        hits: int [default: 1],

        first_seen_at: timestamp [auto_now],
        last_seen_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "scam_domains_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, domain) as "scam_domains_guildId_domain_key",
            // Two empty servers are different to a unique index: this one covers
            // the lines of every server.
            (domain) where (guild_id isnull) as "scam_domains_global_domain_key",
        ],
        indexes: [
            (domain) as "scam_domains_domain_idx",
        ],
    },
}
