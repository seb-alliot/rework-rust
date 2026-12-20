use runique::prelude::*;

// Article publié tout seul : annonce Discord recopiée (`msg:<message>`) ou
// résumé de la semaine (`weekly:<année>-W<semaine>`). La clé empêche les
// doublons et retrouve l'article quand l'annonce est modifiée ou supprimée.
model! {
    SiteAutoPost,
    table: "site_auto_posts",
    pk: key => Pk,
    {
        site_id: text [required],
        page_id: Pk [required],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: SitePage via page_id [cascade],
    },
    meta: {
        indexes: [(site_id)],
    },
}
