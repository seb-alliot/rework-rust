use runique::prelude::*;

// Récompense versée pour une action sur le site. La clé de référence rend chaque
// versement unique (jour, page lue, commentaire…) : rejouer ne paie pas deux fois.
model! {
    SiteRewardLog,
    table: "site_reward_logs",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        SiteRewardKind as "SiteRewardKind": [
            Daily = "DAILY",
            Participation = "PARTICIPATION",
            Read = "READ",
            Vote = "VOTE",
        ],
    },
    {
        guild_id: text [required],
        user_id: text [required],
        kind: choice [enum(SiteRewardKind), required],
        ref_key: text [required],
        coins: int [default: 0],
        xp: int [default: 0],

        created_at: timestamp [auto_now],
    },
    meta: {
        unique_together: [
            (guild_id, user_id, ref_key) as "site_reward_logs_key",
        ],
        indexes: [
            (guild_id, user_id, created_at) as "site_reward_logs_guildId_userId_createdAt_idx",
        ],
    },
}
