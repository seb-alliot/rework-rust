use runique::prelude::*;

model! {
    ReputationVote,
    table: "reputation_votes",
    pk: id => Pk,
    enums: {
        ReputationVoteKind: [
            Vote = "VOTE",
            Adjustment = "ADJUSTMENT",
        ],
    },
    {
        guild_id: text [required],
        // Celui qui donne le +rep
        giver_id: text [required],
        // Celui qui reçoit
        receiver_id: text [required],

        kind: choice [enum(ReputationVoteKind), default: "VOTE"],
        // +1 pour un vote ; le nombre de points, signé, pour un ajustement.
        value: int [default: 1],
        reason: text [nullable],

        // Gains réellement versés au receveur pour ce vote, repris s'il est retiré.
        xp_granted: int [default: 0],
        coins_granted: int [default: 0],

        // Message remercié, quand le vote vient d'un message (menu contextuel ou
        // réaction). Le lien se reconstruit avec l'id du serveur.
        channel_id: text [nullable],
        message_id: text [nullable],
        // Emoji de la réaction qui remercie : la même réaction retirée puis remise
        // sur ce message ne compte qu'une fois.
        reaction_emoji: text [nullable],

        // Jour du vote (YYYY-MM-DD) dans le fuseau du serveur : compte la limite du
        // jour et l'attente avant de remercier le même membre (`sameMemberCooldownDays`).
        // `null` pour un ajustement, que ces règles ne concernent pas.
        day: text [nullable],
        created_at: timestamp_tz [auto_now],

        // Dernier vote d'un donneur vers un membre, pour l'attente avant de le remercier à nouveau.
        // Historique du dashboard : du plus récent au plus ancien.
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, giver_id, receiver_id, created_at),
            (guild_id, receiver_id),
            (guild_id, giver_id, day),
            (receiver_id),
            (guild_id, created_at),
        ],
    },
}
