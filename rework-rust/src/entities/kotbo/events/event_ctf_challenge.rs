use runique::prelude::*;

model! {
    EventCtfChallenge,
    table: "event_ctf_challenges",
    columns: camelCase,
    pk: id => Pk,
    {
        event_id: Pk [required],
        title: text [required],
        description: text [required],
        // Le flag attendu
        flag: text [required],
        points: int [default: 100],
        // Rôle Discord attribué à la résolution
        role_id_reward: text [nullable],
        // XP Kotbo attribuée
        xp_reward: int [default: 0],
        image_url: text [nullable],
        sort_order: int [default: 0],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Event via event_id [cascade, cascade] as "event_ctf_challenges_eventId_fkey",
        has_many: EventCtfSolve via challenge_id as solves,
    },
}
