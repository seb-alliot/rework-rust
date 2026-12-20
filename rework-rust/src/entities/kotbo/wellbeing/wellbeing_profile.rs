use runique::prelude::*;

// Fiche confidentielle : ce que la cellule sait d'une personne, sans rien à
// traiter. Une par personne et par serveur ; elle disparaît avec sa dernière note.
model! {
    WellbeingProfile,
    table: "wellbeing_profiles",
    pk: id => Pk,
    {
        guild_id: text [required],
        subject_user_id: text [required],
        // Nom de la personne, chiffré et lié au serveur (wellbeingCrypto).
        subject_name: text [required],
        // Départ du serveur : les notes ne vivent plus que 3 mois.
        subject_left_at: timestamp_tz [nullable],
        // Étiquettes de la cellule posées sur la fiche.
        tag_ids: json [default: "[]"],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        has_many: WellbeingProfileNote via profile_id as notes,
    },
    meta: {
        unique_together: [(guild_id, subject_user_id)],
    },
}
