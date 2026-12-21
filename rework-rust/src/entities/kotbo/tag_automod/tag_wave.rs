use runique::prelude::*;

model! {
    TagWave,
    table: "tag_waves",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        tag_guild_id: text [nullable],
        tag: text [nullable],
        user_ids: array(text) [nullable, default: []],
        // ARRIVALS | MASS_ADOPT
        kind: text [default: "ARRIVALS"],
        // OPEN | SANCTIONED | IGNORED | BLOCKED
        status: text [default: "OPEN"],
        alert_channel_id: text [nullable],
        alert_message_id: text [nullable],
        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    meta: {
        indexes: [
            (guild_id, created_at) as "tag_waves_guildId_createdAt_idx",
            (tag_guild_id) as "tag_waves_tagGuildId_idx",
        ],
    },
}
