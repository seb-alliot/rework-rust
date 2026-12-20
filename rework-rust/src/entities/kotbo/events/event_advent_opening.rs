use runique::prelude::*;

// Case du calendrier de l'avent ouverte par un membre. L'unicité fait qu'un
// double clic ne paie pas deux fois la même case.
model! {
    EventAdventOpening,
    table: "event_advent_openings",
    pk: id => Pk,
    {
        event_id: Pk [required],
        guild_id: text [required],
        user_id: text [required],
        day: int [required],
        amount: int [required],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Event via event_id [cascade],
    },
    meta: {
        unique_together: [(event_id, user_id, day)],
    },
}
