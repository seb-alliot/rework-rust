use runique::prelude::*;

// Camp d'un pari : une issue sur laquelle on mise, ou une équipe.
model! {
    ClanBetSide,
    table: "clan_bet_sides",
    columns: camelCase,
    pk: id => Pk,
    {
        bet_id: Pk [required],

        // Ordre d'affichage, et identité stable du camp dans les `customId` de
        // boutons : un libellé change, une position non.
        position: int [required],
        label: text [required],

        // Nombre de places, `null` pour un camp qui se remplit sans limite. En
        // `PER_SIDE`, la capacité est obligatoire : c'est elle qui rend la mise
        // individuelle calculable dès la création.
        capacity: int [nullable],
    },
    relations: {
        belongs_to: ClanBet via bet_id [cascade, cascade] as "clan_bet_sides_betId_fkey",
        has_many: ClanBetParticipant via side_id as participants,
    },
    meta: {
        unique_together: [
            (bet_id, position) as "clan_bet_sides_betId_position_key",
        ],
    },
}
