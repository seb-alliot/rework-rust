use runique::prelude::*;

model! {
    GuildInvite,
    table: "guild_invites",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        code: text [required, unique],

        inviter_id: text [nullable],
        inviter_tag: text [nullable],
        // Provenance personnalisée (TikTok, Instagram, campagne, etc.)
        source_label: text [nullable],

        uses: int [default: 0],
        max_uses: int [nullable],
        expires_at: timestamp [nullable],

        is_temporary: bool [default: false],
        is_deleted: bool [default: false],
        is_suspended: bool [default: false],
        // Roles given on arrival, and accounts allowed to use it (empty = anyone).
        join_role_ids: array(text) [nullable, default: []],
        allowed_user_ids: array(text) [nullable, default: []],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "guild_invites_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, inviter_id) as "guild_invites_guildId_inviterId_idx",
            (guild_id, created_at) as "guild_invites_guildId_createdAt_idx",
        ],
    },
}
