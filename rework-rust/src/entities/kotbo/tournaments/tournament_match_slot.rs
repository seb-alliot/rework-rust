use runique::prelude::*;

// Heure et lieu d'un match, posés sur sa case du tableau : ils ne dépendent pas des joueurs,
// qui peuvent ne pas être connus encore.
model! {
    TournamentMatchSlot,
    table: "tournament_match_slots",
    columns: camelCase,
    pk: id => Pk,
    {
        tournament_id: Pk [required],
        guild_id: text [required],
        phase: int [required],
        stage: text [required],
        round: int [required],
        position: int [required],
        starts_at: timestamp [nullable],
        place: text [default: ""],
    },
    relations: {
        belongs_to: Tournament via tournament_id [cascade, cascade] as "tournament_match_slots_tournamentId_fkey",
    },
    meta: {
        unique_together: [
            (tournament_id, phase, stage, round, position) as "tournament_match_slots_tournamentId_phase_stage_round_posit_key",
        ],
    },
}
