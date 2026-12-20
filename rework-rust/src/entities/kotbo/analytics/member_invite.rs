use runique::prelude::*;

model! {
    MemberInvite,
    table: "member_invites",
    pk: id => Pk,
    {
        guild_id: text [required],
        // L'utilisateur qui a rejoint
        user_id: text [required],

        invite_code: text [nullable],
        // L'utilisateur qui a invité
        inviter_id: text [nullable],
        inviter_tag: text [nullable],

        joined_at: timestamp_tz [auto_now],
        // Quand l'utilisateur est parti
        left_at: timestamp_tz [nullable],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, inviter_id),
            (guild_id, joined_at),
            (guild_id, invite_code),
            (guild_id, user_id, joined_at),
        ],
    },
}
