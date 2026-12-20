use runique::prelude::*;

// Vote compté (et récompensé) : un par fenêtre de délai, par site et par membre.
model! {
    SiteVote,
    table: "site_votes",
    pk: id => Pk,
    {
        vote_site_id: Pk [required],
        guild_id: text [required],
        user_id: text [required],
        window: int [required],
        // "webhook" (le site de classement prévient) ou "check" (vérifié à la demande).
        source: text [required],
        coins: int [default: 0],
        xp: int [default: 0],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: SiteVoteSite via vote_site_id [cascade],
    },
    meta: {
        unique_together: [(vote_site_id, user_id, window)],
        indexes: [
            (guild_id, created_at),
            (guild_id, user_id, created_at),
        ],
    },
}
