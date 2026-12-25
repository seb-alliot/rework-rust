use runique::prelude::*;

model! {
    SiteComment,
    table: "site_comments",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        SiteCommentStatus as "SiteCommentStatus": [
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

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: SitePage via page_id [cascade, cascade] as "site_comments_pageId_fkey",
    },
    meta: {
        indexes: [
            (page_id, status, created_at) as "site_comments_pageId_status_createdAt_idx",
            (guild_id, status, created_at) as "site_comments_guildId_status_createdAt_idx",
        ],
    },
}
