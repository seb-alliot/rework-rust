use runique::prelude::*;

// Journal des mouvements de RP : alimente le graphe du dashboard et permet de
// justifier une perte auprès d'un membre. Purgé au-delà de 90 jours.
model! {
    RankedRpLog,
    table: "ranked_rp_logs",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],

        delta: int [required],
        // RP après application, pour rejouer une courbe sans recalcul.
        rp_after: int [required],
        // 'text' | 'voice' | 'reaction' | 'event' | 'manual' | 'decay' | 'season'
        source: text [required],
        detail: text [nullable],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, user_id, created_at),
            (guild_id, created_at),
        ],
    },
}
