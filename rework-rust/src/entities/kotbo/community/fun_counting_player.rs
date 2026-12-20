use runique::prelude::*;

// Bilan d'un joueur au comptage. score = bons nombres - 100 par erreur,
// tenu en colonne pour trier le classement en base.
model! {
    FunCountingPlayer,
    table: "fun_counting_players",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        correct: int [default: 0],
        failed: int [default: 0],
        score: int [default: 0],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, user_id)],
        indexes: [(guild_id, score)],
    },
}
