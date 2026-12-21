use runique::prelude::*;

// Case du calendrier de l'avent ouverte par un membre. L'unicité fait qu'un
// double clic ne paie pas deux fois la même case.
model! {
    EventAdventOpening,
    table: "event_advent_openings",
    columns: camelCase,
    pk: id => Pk,
    {
        event_id: Pk [required],
        guild_id: text [required],
        user_id: text [required],
        day: int [required],
        amount: int [required],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Event via event_id [cascade, cascade] as "event_advent_openings_eventId_fkey",
    },
    meta: {
        unique_together: [
            (event_id, user_id, day) as "event_advent_openings_eventId_userId_day_key",
        ],
    },
}
