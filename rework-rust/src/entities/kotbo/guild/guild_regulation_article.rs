use runique::prelude::*;

model! {
    GuildRegulationArticle,
    table: "guild_regulation_articles",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        title: text [required],
        description: text [required],
        emoji: text [nullable],
        sort_order: int [default: 0],
        enabled: bool [default: true],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "guild_regulation_articles_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, enabled, sort_order) as "guild_regulation_articles_guildId_enabled_sortOrder_idx",
        ],
    },
}
