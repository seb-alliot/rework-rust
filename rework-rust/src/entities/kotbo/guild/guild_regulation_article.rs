use runique::prelude::*;

model! {
    GuildRegulationArticle,
    table: "guild_regulation_articles",
    pk: id => Pk,
    {
        guild_id: text [required],
        title: text [required],
        description: text [required],
        emoji: text [nullable],
        sort_order: int [default: 0],
        enabled: bool [default: true],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [(guild_id, enabled, sort_order)],
    },
}
