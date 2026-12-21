use runique::prelude::*;

model! {
    SiteForumPost,
    table: "site_forum_posts",
    columns: camelCase,
    pk: id => Pk,
    {
        topic_id: Pk [required],
        guild_id: text [required],

        author_id: text [required],
        // Nom et avatar au moment du message : l'auteur peut avoir quitté le serveur.
        author_name: text [required],
        author_avatar: text [nullable],
        content: text [required],
        // [{ name, url, contentType }] : pièces jointes venues de Discord.
        attachments: json_binary [default: "[]"],
        // MIRROR : message Discord correspondant.
        message_id: text [nullable, unique],
        // "site" ou "discord".
        source: text [default: "site"],

        created_at: timestamp [auto_now],
        edited_at: timestamp [nullable],
        deleted_at: timestamp [nullable],
    },
    relations: {
        belongs_to: SiteForumTopic via topic_id [cascade, cascade] as "site_forum_posts_topicId_fkey",
    },
    meta: {
        indexes: [
            (topic_id, created_at) as "site_forum_posts_topicId_createdAt_idx",
            (guild_id, created_at) as "site_forum_posts_guildId_createdAt_idx",
        ],
    },
}
