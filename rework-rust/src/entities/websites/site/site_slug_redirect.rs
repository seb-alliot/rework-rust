use runique::prelude::*;

// Ancien slug, gardé pour que les liens déjà partagés continuent de marcher.
model! {
    SiteSlugRedirect,
    table: "site_slug_redirects",
    columns: camelCase,
    pk: slug => Pk,
    {
        site_id: Pk [required],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: CommunitySite via site_id [cascade, cascade] as "site_slug_redirects_siteId_fkey",
    },
    meta: {
        indexes: [
            (site_id) as "site_slug_redirects_siteId_idx",
        ],
    },
}
