use runique::prelude::*;

// Demande de validation d'invitation : l'invitation d'origine est supprimée,
// et recréée seulement si le staff approuve.
model! {
    InviteApprovalRequest,
    table: "invite_approval_requests",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],

        creator_id: text [required],
        channel_id: text [required],
        // Code de l'invitation supprimée (trace)
        invite_code: text [nullable],
        max_uses: int [default: 1],
        max_age_sec: int [default: 86400],
        temporary: bool [default: false],

        // PENDING | APPROVED | REJECTED
        status: text [default: "PENDING"],
        handled_by_id: text [nullable],
        handled_at: timestamp [nullable],
        // Code de l'invitation recréée après approbation
        approved_invite_code: text [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "invite_approval_requests_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, status) as "invite_approval_requests_guildId_status_idx",
        ],
    },
}
