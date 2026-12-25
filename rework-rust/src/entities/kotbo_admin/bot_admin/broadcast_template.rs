use runique::prelude::*;

model! {
    BroadcastTemplate,
    table: "broadcast_templates",
    columns: camelCase,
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
        target_guilds: array(text) [nullable, default: []],
        channel_pref: text [default: "AUTO"],
        translations: json_binary [nullable],

        created_by: text [required],
        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    meta: {
        indexes: [
            (created_by) as "broadcast_templates_createdBy_idx",
        ],
    },
}
