use runique::prelude::*;

model! {
    SiteComment,
    table: "site_comments",
    pk: id => Pk,
    enums: {
        SiteCommentStatus: [
            Visible = "VISIBLE",
            Pending = "PENDING",
            Hidden = "HIDDEN",
        ],
    },
    {
        page_id: Pk [required],
        guild_id: text [required],
        author_id: text [required],
        author_name: text [required],
        author_avatar: text [nullable],
        content: text [required],

        status: choice [enum(SiteCommentStatus), default: "VISIBLE"],
        moderation_reason: text [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: SitePage via page_id [cascade],
    },
    meta: {
        indexes: [
            (page_id, status, created_at),
            (guild_id, status, created_at),
        ],
    },
}
