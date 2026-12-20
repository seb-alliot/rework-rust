use runique::prelude::*;

// Un assaut livré par un membre. C'est ce qui porte le partage des récompenses : sans le
// détail des dégâts, le prorata ne serait ni calculable ni vérifiable.
// Assauts achetés par un membre sur un raid donné, cumulés.
//
// La ligne vit et meurt avec le raid : un bonus n'a de sens que dans la fenêtre où il a
// été bu, et le garder d'une semaine sur l'autre laisserait arriver au raid suivant avec
// une avance que personne n'aurait vu venir.
model! {
    RpgRaidBonus,
    table: "rpg_raid_bonuses",
    pk: id => Pk,
    {
        raid_id: Pk [required],
        user_id: text [required],

        extra_assaults: int [default: 0],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: RpgRaid via raid_id [cascade],
    },
    meta: {
        unique_together: [(raid_id, user_id)],
    },
}
