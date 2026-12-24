use runique::prelude::*;

// What a channel was before Kotbo archived it, to restore it as is. One row
// per channel: a new archiving replaces the previous one.
model! {
    ChannelHealthArchive,
    table: "channel_health_archives",
    columns: camelCase,
    pk: (guild_id, channel_id),
    {
        guild_id: text [required],
        channel_id: text [required],
        channel_name: text [required],

        previous_parent_id: text [nullable],
        previous_position: int [default: 0],
        // [{ id, type, allow, deny }], permissions as text bitfields
        permission_overwrites: json_binary [default: "[]"],

        archived_at: timestamp [auto_now],
        restored_at: timestamp [nullable],
        restored_by: text [nullable],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "channel_health_archives_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, restored_at) as "channel_health_archives_guildId_restoredAt_idx",
        ],
    },
}
