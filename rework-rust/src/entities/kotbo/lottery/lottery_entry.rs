use runique::prelude::*;

// Tickets d'un membre dans une loterie. L'unicité et l'incrément conditionnel sur
// `tickets` tiennent le plafond par membre face aux clics simultanés.
model! {
    LotteryEntry,
    table: "lottery_entries",
    columns: camelCase,
    pk: id => Pk,
    {
        lottery_id: Pk [required],
        guild_id: text [required],
        user_id: text [required],
        tickets: int [default: 0],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Lottery via lottery_id [cascade, cascade] as "lottery_entries_lotteryId_fkey",
    },
    meta: {
        unique_together: [
            (lottery_id, user_id) as "lottery_entries_lotteryId_userId_key",
        ],
    },
}
