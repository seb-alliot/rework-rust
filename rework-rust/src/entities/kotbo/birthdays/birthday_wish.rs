use runique::prelude::*;

model! {
    BirthdayWish,
    table: "birthday_wishes",
    pk: id => Pk,
    {
        message_id: text [required],
        wisher_id: text [required],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: BirthdayAnnouncement via message_id [cascade],
    },
    meta: {
        unique_together: [(message_id, wisher_id)],
    },
}
