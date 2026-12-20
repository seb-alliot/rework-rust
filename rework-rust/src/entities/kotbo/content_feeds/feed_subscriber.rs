use runique::prelude::*;

model! {
    FeedSubscriber,
    table: "feed_subscribers",
    pk: id => Pk,
    {
        feed_id: Pk [required],
        user_id: text [required],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Feed via feed_id [cascade],
    },
    meta: {
        unique_together: [(feed_id, user_id)],
    },
}
