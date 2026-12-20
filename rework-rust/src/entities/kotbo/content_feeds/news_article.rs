use runique::prelude::*;

model! {
    NewsArticle,
    table: "news_articles",
    pk: id => Pk,
    {
        guild_id: text [required],
        title: text [required],
        content: text [required],
        summary: text [nullable],
        image_url: text [nullable],

        author_id: text [required],
        author_name: text [required],
        author_avatar: text [nullable],

        is_global: bool [default: true],
        category: text [default: "Mise à jour"],
        subcategory: text [default: ""],
        published: bool [default: true],

        published_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, published_at),
            (is_global, published_at),
        ],
    },
}
