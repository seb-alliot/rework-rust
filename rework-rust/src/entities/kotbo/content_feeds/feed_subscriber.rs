use runique::prelude::*;

model! {
    FeedSubscriber,
    table: "feed_subscribers",
    columns: camelCase,
    pk: id => Pk,
    {
        feed_id: Pk [required],
        user_id: text [required],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Feed via feed_id [cascade, cascade] as "feed_subscribers_feedId_fkey",
    },
    meta: {
        unique_together: [
            (feed_id, user_id) as "feed_subscribers_feedId_userId_key",
        ],
    },
}
