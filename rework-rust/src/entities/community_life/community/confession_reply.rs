use runique::prelude::*;

model! {
    ConfessionReply,
    table: "confession_replies",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        confession_id: Pk [required],
        author_id: text [required],
        // Mask of a member, the same through a confession; null for its author.
        mask: int [nullable],
        content: text [required],
        message_id: text [nullable],
        deleted_at: timestamp [nullable],
        deleted_by: text [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Confession via confession_id [cascade, cascade] as "confession_replies_confessionId_fkey",
    },
    meta: {
        indexes: [
            (confession_id, author_id) as "confession_replies_confessionId_authorId_idx",
            (guild_id, author_id, created_at) as "confession_replies_guildId_authorId_createdAt_idx",
        ],
    },
}
