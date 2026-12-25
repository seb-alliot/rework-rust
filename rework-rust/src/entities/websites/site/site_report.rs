use runique::prelude::*;

// « Signaler ce site » : remonte à l'administration Kotbo, pas au serveur.
model! {
    SiteReport,
    table: "site_reports",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        SiteReportStatus as "SiteReportStatus": [
            Open = "OPEN",
            Resolved = "RESOLVED",
            Dismissed = "DISMISSED",
        ],
    },
    {
        site_id: Pk [required],
        guild_id: text [required],
        page_id: text [nullable],
        path: text [required],
        reason: text [required],
        details: text [nullable],
        // Hash salé du jour de l'adresse IP : limite les signalements en rafale
        // sans conserver l'adresse.
        reporter_hash: text [required],

        status: choice [enum(SiteReportStatus), default: "OPEN"],
        resolved_by_id: text [nullable],
        resolved_at: timestamp [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: CommunitySite via site_id [cascade, cascade] as "site_reports_siteId_fkey",
    },
    meta: {
        indexes: [
            (status, created_at) as "site_reports_status_createdAt_idx",
            (site_id, created_at) as "site_reports_siteId_createdAt_idx",
        ],
    },
}
