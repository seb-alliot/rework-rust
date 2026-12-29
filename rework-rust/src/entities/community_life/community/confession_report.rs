use runique::prelude::*;

model! {
    ConfessionReport,
    table: "confession_reports",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        confession_id: Pk [required],
        reply_id: Pk [nullable],
        // The confession or the reply reported: a member reports it only once.
        target_id: text [required],
        reporter_id: text [required],
        reason: text [required],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Confession via confession_id [cascade, cascade] as "confession_reports_confessionId_fkey",
        belongs_to: ConfessionReply via reply_id [cascade, cascade] as "confession_reports_replyId_fkey",
    },
    meta: {
        unique_together: [
            (target_id, reporter_id) as "confession_reports_targetId_reporterId_key",
        ],
        indexes: [
            (confession_id) as "confession_reports_confessionId_idx",
            (reply_id) as "confession_reports_replyId_idx",
        ],
    },
}
