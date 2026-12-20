use runique::prelude::*;

model! {
    GuildInvite,
    table: "guild_invites",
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
        expires_at: timestamp_tz [nullable],

        is_temporary: bool [default: false],
        is_deleted: bool [default: false],
        is_suspended: bool [default: false],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [(guild_id, inviter_id)],
    },
}
