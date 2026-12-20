use runique::prelude::*;

// XP de chaque membre à l'ouverture de la saison. Le classement de saison est
// l'XP actuelle moins cette valeur : rien n'est remis à zéro. Un membre sans
// ligne (arrivé en cours de saison) part de 0. Supprimées à la clôture, une
// fois le classement figé dans `SeasonSnapshot`.
model! {
    SeasonBaseline,
    table: "season_baselines",
    pk: id => Pk,
    {
        season_id: Pk [required],
        user_id: text [required],
        xp: int [required],
    },
    relations: {
        belongs_to: LevelingSeason via season_id [cascade],
    },
    meta: {
        unique_together: [(season_id, user_id)],
    },
}
