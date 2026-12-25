use runique::prelude::*;

// Engagement d'une personne dans un camp.
//
// Les montants réellement prélevés sont conservés ici parce que le crédit est
// plafonné à la source et que le plafond de saison peut rogner un prélèvement :
// redistribuer la mise théorique plutôt que l'engagement réel créerait des
// points de clan à partir de rien.
model! {
    ClanBetParticipant,
    table: "clan_bet_participants",
    columns: camelCase,
    pk: id => Pk,
    {
        bet_id: Pk [required],
        side_id: Pk [required],

        // Compte qui a cliqué, tel qu'il est mentionné dans les annonces.
        user_id: text [required],
        // Identifiant sous lequel ses points de clan sont comptés. Un membre à
        // comptes liés n'a qu'une ligne de contribution : c'est cette clé qui est
        // débitée, et c'est sur elle que porte l'unicité, sinon il suffirait de
        // basculer sur son double pour rejoindre deux fois le même pari.
        user_key: text [required],

        // Clan figé à l'entrée. Un membre peut en changer pendant le pari ; sans
        // cette colonne, le remboursement ou le gain atterrirait sur une ligne de
        // contribution qui n'a jamais été débitée.
        clan_id: text [nullable],

        // INVITED | JOINED | DECLINED
        //
        // `INVITED` est une place réservée qui n'a rien prélevé : c'est ce qui donne
        // à la personne défiée l'exclusivité du bouton d'acceptation.
        status: text [default: "JOINED"],

        // Ce que cette personne devait engager, figé à l'entrée. En `PER_SIDE`, il
        // dépend du nombre de places du camp et diffère donc de `ClanBet.stake`.
        stake: int [default: 0],

        // Points réellement prélevés sur son solde.
        escrow: int [default: 0],
        // Part de sa mise engagée à crédit, quand le mode dette est ouvert.
        //
        // Cette part est de la valeur réelle dans le pot, sinon le gagnant toucherait
        // moins que la mise annoncée. Au verdict, un perdant garde sa dette ; un
        // gagnant voit la sienne remboursée sur son gain, puisque tout crédit de
        // points de clan passe d'abord par le remboursement. En cas d'annulation,
        // chacun récupère son escrow et voit sa part à crédit effacée.
        debt: int [default: 0],

        // Ce qui lui a été versé au verdict, et la part partie en remboursement de sa
        // dette. Conservés pour que le récapitulatif explique l'écart entre l'enjeu
        // annoncé et ce qui est réellement arrivé au classement.
        payout: int [default: 0],
        debt_repaid: int [default: 0],

        joined_at: timestamp [auto_now],

        // Le reliquat d'un partage inéquitable revient au premier inscrit du camp.
    },
    relations: {
        belongs_to: ClanBet via bet_id [cascade, cascade] as "clan_bet_participants_betId_fkey",
        belongs_to: ClanBetSide via side_id [cascade, cascade] as "clan_bet_participants_sideId_fkey",
    },
    meta: {
        unique_together: [
            (bet_id, user_key) as "clan_bet_participants_betId_userKey_key",
        ],
        indexes: [
            (bet_id, side_id, joined_at) as "clan_bet_participants_betId_sideId_joinedAt_idx",
            (user_id, status) as "clan_bet_participants_userId_status_idx",
        ],
    },
}
