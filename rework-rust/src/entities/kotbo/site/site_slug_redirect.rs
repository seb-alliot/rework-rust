use runique::prelude::*;

// Ancien slug, gardé pour que les liens déjà partagés continuent de marcher.
model! {
    SiteSlugRedirect,
    table: "site_slug_redirects",
    pk: slug => Pk,
    {
        site_id: Pk [required],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: CommunitySite via site_id [cascade],
    },
    meta: {
        indexes: [(site_id)],
    },
}
