use runique::prelude::*;

// Tickets d'un membre dans une loterie. L'unicité et l'incrément conditionnel sur
// `tickets` tiennent le plafond par membre face aux clics simultanés.
model! {
    LotteryEntry,
    table: "lottery_entries",
    pk: id => Pk,
    {
        lottery_id: Pk [required],
        guild_id: text [required],
        user_id: text [required],
        tickets: int [default: 0],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Lottery via lottery_id [cascade],
    },
    meta: {
        unique_together: [(lottery_id, user_id)],
    },
}
