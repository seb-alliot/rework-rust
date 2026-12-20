use runique::prelude::*;

model! {
    BroadcastTemplate,
    table: "broadcast_templates",
    pk: id => Pk,
    {
        name: text [required],
        title: text [nullable],
        message: text [required],
        color: text [default: "#5865F2"],
        thumbnail_url: text [nullable],
        image_url: text [nullable],
        footer_text: text [nullable],
        target: text [default: "ALL"],
        target_guilds: json [default: "[]"],
        channel_pref: text [default: "AUTO"],
        translations: json [nullable],

        created_by: text [required],
        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    meta: {
        indexes: [(created_by)],
    },
}
