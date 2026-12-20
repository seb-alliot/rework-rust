use runique::prelude::*;

model! {
    SiteForumTopic,
    table: "site_forum_topics",
    pk: id => Pk,
    {
        category_id: Pk [required],
        guild_id: text [required],

        title: text [required],
        author_id: text [required],
        // MIRROR : fil Discord du sujet.
        thread_id: text [nullable, unique],
        pinned: bool [default: false],
        locked: bool [default: false],
        // Question résolue : étiquette « Résolu » du fil Discord, ou réponse acceptée
        // (✅ de l'auteur sur Discord, ou bouton sur le site). Sert au balisage
        // questions-réponses des moteurs de recherche.
        solved: bool [default: false],
        accepted_post_id: text [nullable],

        reply_count: int [default: 0],
        last_post_at: timestamp_tz [auto_now],
        last_post_by: text [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
        deleted_at: timestamp_tz [nullable],
    },
    relations: {
        belongs_to: SiteForumCategory via category_id [cascade],
        has_many: SiteForumPost via topic_id as posts,
    },
    meta: {
        indexes: [
            (category_id, deleted_at, pinned, last_post_at) as "idx_site_forum_topics_last_post_at",
            (guild_id),
        ],
    },
}
