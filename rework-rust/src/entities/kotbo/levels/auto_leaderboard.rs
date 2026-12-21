use runique::prelude::*;

model! {
    AutoLeaderboard,
    table: "auto_leaderboards",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        channel_id: text [required],
        message_id: text [nullable],
        // "messages" | "voice" | "mixed" | "xp"
        kind: text [required, column: "type"],
        // "image" | "embed"
        style: text [default: "image"],
        period_days: int [default: 30],
        enabled: bool [default: true],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "auto_leaderboards_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, channel_id, kind) as "auto_leaderboards_guildId_channelId_type_key",
        ],
    },
}
