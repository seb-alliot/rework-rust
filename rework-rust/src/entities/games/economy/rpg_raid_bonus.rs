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
    columns: camelCase,
    pk: id => Pk,
    {
        raid_id: Pk [required],
        user_id: text [required],

        extra_assaults: int [default: 0],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: RpgRaid via raid_id [cascade, cascade] as "rpg_raid_bonuses_raidId_fkey",
    },
    meta: {
        unique_together: [
            (raid_id, user_id) as "rpg_raid_bonuses_raidId_userId_key",
        ],
    },
}
