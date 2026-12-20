use runique::prelude::*;

model! {
    MessageLog,
    table: "message_logs",
    pk: id => Pk,
    {
        guild_id: text [required],
        channel_id: text [required],
        channel_name: text [required],
        message_id: text [required, unique],
        author_id: text [required],
        author_name: text [required],
        author_avatar: text [nullable],
        is_bot: bool [default: false],
        content: text [default: ""],
        // [{ name, url, contentType }]
        attachments: json [nullable],
        embed_count: int [default: 0],
        has_attachment: bool [default: false],
        // Analytics sociales : qui mentionne qui, qui répond à qui
        mentioned_user_ids: json [default: "[]"],
        // Auteur du message auquel celui-ci répond
        replied_to_author_id: text [nullable],
        created_at: timestamp_tz [required],
        edited_at: timestamp_tz [nullable],
        deleted_at: timestamp_tz [nullable],
        logged_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, created_at),
            (guild_id, channel_id),
            (guild_id, author_id, created_at),
            (guild_id, deleted_at),
            (guild_id, replied_to_author_id),
        ],
    },
}
