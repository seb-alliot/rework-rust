use runique::prelude::*;

// Pièces offertes par un membre à un membre fêté, depuis l'annonce. Gardé avec
// l'annonce une semaine, pour compter les cadeaux sur son bouton.
model! {
    BirthdayGift,
    table: "birthday_gifts",
    columns: camelCase,
    pk: id => Pk,
    {
        message_id: text [required],
        giver_id: text [required],
        recipient_id: text [required],
        amount: int [required],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: BirthdayAnnouncement via message_id [cascade, cascade] as "birthday_gifts_messageId_fkey",
    },
    meta: {
        indexes: [
            (message_id) as "birthday_gifts_messageId_idx",
        ],
    },
}
