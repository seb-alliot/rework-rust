use runique::prelude::*;

model! {
    BirthdayWish,
    table: "birthday_wishes",
    columns: camelCase,
    pk: id => Pk,
    {
        message_id: text [required],
        wisher_id: text [required],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: BirthdayAnnouncement via message_id [cascade, cascade] as "birthday_wishes_messageId_fkey",
    },
    meta: {
        unique_together: [
            (message_id, wisher_id) as "birthday_wishes_messageId_wisherId_key",
        ],
    },
}
