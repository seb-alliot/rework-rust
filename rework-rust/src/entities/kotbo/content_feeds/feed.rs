use runique::prelude::*;

model! {
    Feed,
    table: "feeds",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        url: text [required],
        category: text [required],
        language: text [nullable],
        enabled: bool [default: true],
        auto_publish: bool [default: false],
        include_keywords: array(text) [nullable, default: []],
        exclude_keywords: array(text) [nullable, default: []],
        ignored_keywords: array(text) [nullable, default: []],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "feeds_guildId_fkey",
        has_many: FeedItem via feed_id as items,
        has_many: FeedSubscriber via feed_id as subscribers,
    },
    meta: {
        indexes: [
            (guild_id) as "feeds_guildId_idx",
        ],
    },
}
