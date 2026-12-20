use runique::prelude::*;

model! {
    TagWave,
    table: "tag_waves",
    pk: id => Pk,
    {
        guild_id: text [required],
        tag_guild_id: text [nullable],
        tag: text [nullable],
        user_ids: json [default: "[]"],
        // ARRIVALS | MASS_ADOPT
        kind: text [default: "ARRIVALS"],
        // OPEN | SANCTIONED | IGNORED | BLOCKED
        status: text [default: "OPEN"],
        alert_channel_id: text [nullable],
        alert_message_id: text [nullable],
        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    meta: {
        indexes: [
            (guild_id, created_at),
            (tag_guild_id),
        ],
    },
}
