use runique::prelude::*;

model! {
    Feed,
    table: "feeds",
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        url: text [required],
        category: text [required],
        language: text [nullable],
        enabled: bool [default: true],
        auto_publish: bool [default: false],
        include_keywords: json [default: "[]"],
        exclude_keywords: json [default: "[]"],
        ignored_keywords: json [default: "[]"],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        has_many: FeedItem via feed_id as items,
        has_many: FeedSubscriber via feed_id as subscribers,
    },
    meta: {
        indexes: [(guild_id)],
    },
}
