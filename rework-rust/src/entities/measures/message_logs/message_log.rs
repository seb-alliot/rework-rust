use runique::prelude::*;

model! {
    MessageLog,
    table: "message_logs",
    columns: camelCase,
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
        attachments: json_binary [nullable],
        embed_count: int [default: 0],
        has_attachment: bool [default: false],
        // Analytics sociales : qui mentionne qui, qui répond à qui
        mentioned_user_ids: array(text) [nullable, default: []],
        // Auteur du message auquel celui-ci répond
        replied_to_author_id: text [nullable],
        created_at: timestamp [required],
        edited_at: timestamp [nullable],
        deleted_at: timestamp [nullable],
        logged_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "message_logs_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, created_at) as "message_logs_guildId_createdAt_idx",
            (guild_id, channel_id) as "message_logs_guildId_channelId_idx",
            (guild_id, author_id, created_at) as "message_logs_guildId_authorId_createdAt_idx",
            (guild_id, deleted_at) as "message_logs_guildId_deletedAt_idx",
            (guild_id, replied_to_author_id) as "message_logs_guildId_repliedToAuthorId_idx",
            (content) using contains as "message_logs_content_trgm_idx",
        ],
    },
}
