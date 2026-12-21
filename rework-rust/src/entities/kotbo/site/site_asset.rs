use runique::prelude::*;

// Image téléversée, rangée sur le disque du VPS sous `storageKey`.
model! {
    SiteAsset,
    table: "site_assets",
    columns: camelCase,
    pk: id => Pk,
    {
        site_id: Pk [required],
        guild_id: text [required],
        file_name: text [required],
        storage_key: text [required],
        mime_type: text [required],
        size_bytes: int [required],
        width: int [nullable],
        height: int [nullable],
        // Un même fichier téléversé deux fois n'est stocké qu'une fois par site.
        sha256: text [required],
        uploaded_by_id: text [required],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: CommunitySite via site_id [cascade, cascade] as "site_assets_siteId_fkey",
    },
    meta: {
        unique_together: [
            (site_id, sha256) as "site_assets_siteId_sha256_key",
        ],
        indexes: [
            (site_id, created_at) as "site_assets_siteId_createdAt_idx",
        ],
    },
}
