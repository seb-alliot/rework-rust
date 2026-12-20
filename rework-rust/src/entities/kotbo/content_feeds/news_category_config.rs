use runique::prelude::*;

model! {
    NewsCategoryConfig,
    table: "news_category_configs",
    pk: id => Pk,
    {
        guild_id: text [required],
        category: text [required],
        subcategory: text [default: ""],
        channel_id: text [required],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, category, subcategory)],
    },
}
