use runique::prelude::*;

// Une ligne par publication : l'historique se lit et se restaure d'ici.
model! {
    SitePageRevision,
    table: "site_page_revisions",
    columns: camelCase,
    pk: id => Pk,
    {
        page_id: Pk [required],
        guild_id: text [required],
        title: text [required],
        content: json_binary [required],
        author_id: text [required],
        note: text [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: SitePage via page_id [cascade, cascade] as "site_page_revisions_pageId_fkey",
    },
    meta: {
        indexes: [
            (page_id, created_at) as "site_page_revisions_pageId_createdAt_idx",
        ],
    },
}
