use runique::prelude::*;

// Article publié tout seul : annonce Discord recopiée (`msg:<message>`) ou
// résumé de la semaine (`weekly:<année>-W<semaine>`). La clé empêche les
// doublons et retrouve l'article quand l'annonce est modifiée ou supprimée.
model! {
    SiteAutoPost,
    table: "site_auto_posts",
    columns: camelCase,
    pk: key => Pk,
    {
        site_id: text [required],
        page_id: Pk [required],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: SitePage via page_id [cascade, cascade] as "site_auto_posts_pageId_fkey",
    },
    meta: {
        indexes: [
            (site_id) as "site_auto_posts_siteId_idx",
        ],
    },
}
