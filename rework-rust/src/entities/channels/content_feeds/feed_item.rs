use runique::prelude::*;

model! {
    FeedItem,
    table: "feed_items",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        InterestDecision as "InterestDecision": [
            Allowed = "ALLOWED",
            FilteredOut = "FILTERED_OUT",
        ],
        ItemStatus as "ItemStatus": [
            Pending = "PENDING",
            Approved = "APPROVED",
            Rejected = "REJECTED",
        ],
    },
    {
        feed_id: Pk [required],
        title: text [required],
        title_translated: text [nullable],
        interest_score: float [nullable],
        interest_decision: choice [enum(InterestDecision), default: "ALLOWED"],
        interest_reason: text [nullable],
        topics: array(text) [nullable, default: []],
        status: choice [enum(ItemStatus), default: "PENDING"],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Feed via feed_id [cascade, cascade] as "feed_items_feedId_fkey",
    },
}
