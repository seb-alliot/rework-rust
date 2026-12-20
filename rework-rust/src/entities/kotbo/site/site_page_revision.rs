use runique::prelude::*;

// Une ligne par publication : l'historique se lit et se restaure d'ici.
model! {
    SitePageRevision,
    table: "site_page_revisions",
    pk: id => Pk,
    {
        page_id: Pk [required],
        guild_id: text [required],
        title: text [required],
        content: json [required],
        author_id: text [required],
        note: text [nullable],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: SitePage via page_id [cascade],
    },
    meta: {
        indexes: [(page_id, created_at)],
    },
}
