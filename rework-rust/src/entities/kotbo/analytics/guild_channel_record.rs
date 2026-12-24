use runique::prelude::*;

// What a channel was, kept once Discord has forgotten it: the row is never
// deleted, `deletedAt` marks it.
model! {
    GuildChannelRecord,
    table: "guild_channel_records",
    columns: camelCase,
    pk: (guild_id, channel_id),
    {
        guild_id: text [required],
        channel_id: text [required],

        name: text [required],
        kind: int [required, column: "type"],
        parent_id: text [nullable],
        parent_name: text [nullable],

        // Temporary voice channel: its creator, and their name at that time.
        is_temp_voice: bool [default: false],
        owner_id: text [nullable],
        owner_name: text [nullable],

        deleted_at: timestamp [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "guild_channel_records_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, owner_id) as "guild_channel_records_guildId_ownerId_idx",
        ],
    },
}
