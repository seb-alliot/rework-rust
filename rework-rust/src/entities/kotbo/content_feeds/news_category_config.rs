use runique::prelude::*;

model! {
    NewsCategoryConfig,
    table: "news_category_configs",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        category: text [required],
        subcategory: text [default: ""],
        channel_id: text [required],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "news_category_configs_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, category, subcategory) as "news_category_configs_guildId_category_subcategory_key",
        ],
    },
}
