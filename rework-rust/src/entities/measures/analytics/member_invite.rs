use runique::prelude::*;

model! {
    MemberInvite,
    table: "member_invites",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // L'utilisateur qui a rejoint
        user_id: text [required],

        invite_code: text [nullable],
        // L'utilisateur qui a invité
        inviter_id: text [nullable],
        inviter_tag: text [nullable],

        joined_at: timestamp [auto_now],
        // Quand l'utilisateur est parti
        left_at: timestamp [nullable],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "member_invites_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, inviter_id) as "member_invites_guildId_inviterId_idx",
            (guild_id, joined_at) as "member_invites_guildId_joinedAt_idx",
            (guild_id, invite_code) as "member_invites_guildId_inviteCode_idx",
            (guild_id, user_id, joined_at) as "member_invites_guildId_userId_joinedAt_idx",
        ],
    },
}
