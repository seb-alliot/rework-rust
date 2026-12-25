use runique::prelude::*;

// Résultat d'un match de tournoi. L'arbre lui-même se recalcule depuis les têtes
// de série : on ne stocke que les scores, avec les deux joueurs qui les ont
// joués. Si un résultat en amont change, les joueurs ne correspondent plus et le
// score devient caduc sans qu'il faille effacer quoi que ce soit en cascade.
model! {
    EventTournamentMatch,
    table: "event_tournament_matches",
    columns: camelCase,
    pk: id => Pk,
    {
        event_id: Pk [required],
        // W arbre principal, L arbre des perdants, GF grande finale, P3 petite finale,
        // G0..Gn poules, PO phase finale après les poules.
        stage: text [default: "W"],
        // 1 = premier tour
        round: int [required],
        // 0 = match du haut de la colonne
        position: int [required],
        player1_id: text [required],
        player2_id: text [required],
        // manches gagnées
        score1: int [default: 0],
        score2: int [default: 0],
        // détail des manches [[11, 7], [9, 11]] quand le tournoi le demande
        sets: json_binary [nullable],

        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Event via event_id [cascade, cascade] as "event_tournament_matches_eventId_fkey",
    },
    meta: {
        unique_together: [
            (event_id, stage, round, position) as "event_tournament_matches_eventId_stage_round_position_key",
        ],
    },
}
