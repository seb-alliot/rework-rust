use runique::prelude::*;

model! {
    SiteForumPost,
    table: "site_forum_posts",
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
        attachments: json [default: "[]"],
        // MIRROR : message Discord correspondant.
        message_id: text [nullable, unique],
        // "site" ou "discord".
        source: text [default: "site"],

        created_at: timestamp_tz [auto_now],
        edited_at: timestamp_tz [nullable],
        deleted_at: timestamp_tz [nullable],
    },
    relations: {
        belongs_to: SiteForumTopic via topic_id [cascade],
    },
    meta: {
        indexes: [
            (topic_id, created_at),
            (guild_id, created_at),
        ],
    },
}
