use runique::prelude::*;

// Visiteur unique du jour (hash salé, sel jamais écrit en base) sur une
// portée : "all" ou "path:/x". Purgé avec les statistiques.
model! {
    SiteVisitor,
    table: "site_visitors",
    pk: id => Pk,
    {
        site_id: text [required],
        date_key: text [required],
        scope: text [required],
        visitor_hash: text [required],

        created_at: timestamp_tz [auto_now],
    },
    meta: {
        unique_together: [(site_id, date_key, scope, visitor_hash)],
        indexes: [(date_key)],
    },
}
