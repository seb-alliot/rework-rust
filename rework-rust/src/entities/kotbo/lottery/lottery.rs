use runique::prelude::*;

// Une loterie : des offres de tickets, des lots classés par rang, un tirage à échéance.
//
// Brouillon tant qu'elle n'est pas publiée : tout se modifie. Une fois ouverte, offres,
// lots, salon et plafond sont figés, des membres ont payé en les lisant ; seuls le
// titre, la description, l'échéance et l'apparence (boutons, annonce) bougent encore.
model! {
    Lottery,
    table: "lotteries",
    pk: id => Pk,
    {
        guild_id: text [required],

        title: text [required],
        description: text [default: ""],
        // Salon de l'annonce. Requis pour publier, pas pour un brouillon.
        channel_id: text [nullable],
        message_id: text [nullable],
        // Salon où le bot pose les demandes de billets libres, avec boutons pour les traiter.
        request_channel_id: text [nullable],
        // Roue animée (GIF) jointe à l'annonce des gagnants.
        wheel_animation: bool [default: true],
        // Apparence de l'annonce : `{ embedColor?, imageUrl?, mineButton? }`, validée par
        // `@kotbo/shared`. Vide = apparence par défaut. Reste modifiable une fois ouverte.
        appearance: json [default: "{}"],

        // DRAFT | OPEN | DRAWN | CANCELLED
        status: text [default: "DRAFT"],

        // Offres de tickets, une par bouton : `[{ kind: 'COINS', coins, tickets }]` ou
        // `[{ kind: 'ITEM', itemId, quantity, tickets }]`, avec l'apparence facultative du
        // bouton (`button: { label?, emoji?, style? }`). Validées par `@kotbo/shared`.
        offers: json [default: "[]"],
        // Lots par rang, le premier au premier tiré : pièces, objet, rôle, ou lot libre
        // (`CUSTOM`) que le staff remet lui-même.
        prizes: json [default: "[]"],

        // Tickets max par membre ; 0 = sans limite.
        max_tickets_per_member: int [default: 10],
        // Plafond de tickets de toute la loterie ; null = sans limite.
        max_tickets: int [nullable],
        // Rôles dont l'un est demandé pour participer ; vide = ouverte à tous.
        required_role_ids: json [default: "[]"],
        // Tickets vendus. Incrémenté dans la transaction d'achat, conditionnée à l'état
        // ouvert : c'est elle qui empêche un achat de se glisser après le tirage.
        ticket_count: int [default: 0],

        ends_at: timestamp_tz [required],
        opened_at: timestamp_tz [nullable],
        drawn_at: timestamp_tz [nullable],
        cancelled_at: timestamp_tz [nullable],
        // Administrateur qui l'a créée, pour le journal.
        created_by: text [nullable],
        // Événement planifié Discord, tenu à jour par le bot tant que la loterie est ouverte.
        discord_event_id: text [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],

        // Balayage des loteries ouvertes arrivées à échéance.
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        has_many: LotteryEntry via lottery_id as entries,
        has_many: LotteryPurchase via lottery_id as purchases,
        has_many: LotteryWinner via lottery_id as winners,
    },
    meta: {
        indexes: [
            (guild_id, created_at),
            (status, ends_at),
        ],
    },
}
