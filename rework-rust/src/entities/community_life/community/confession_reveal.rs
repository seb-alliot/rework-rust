use runique::prelude::*;

// Each time an author was revealed, and by whom.
model! {
    ConfessionReveal,
    table: "confession_reveals",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        confession_id: Pk [required],
        reply_id: Pk [nullable],
        revealed_by: text [required],
        reason: text [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Confession via confession_id [cascade, cascade] as "confession_reveals_confessionId_fkey",
        belongs_to: ConfessionReply via reply_id [cascade, cascade] as "confession_reveals_replyId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, created_at) as "confession_reveals_guildId_createdAt_idx",
            (confession_id) as "confession_reveals_confessionId_idx",
            (reply_id) as "confession_reveals_replyId_idx",
        ],
    },
}
