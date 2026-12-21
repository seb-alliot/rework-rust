use runique::prelude::*;

// Fiche confidentielle : ce que la cellule sait d'une personne, sans rien à
// traiter. Une par personne et par serveur ; elle disparaît avec sa dernière note.
model! {
    WellbeingProfile,
    table: "wellbeing_profiles",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        subject_user_id: text [required],
        // Nom de la personne, chiffré et lié au serveur (wellbeingCrypto).
        subject_name: text [required],
        // Départ du serveur : les notes ne vivent plus que 3 mois.
        subject_left_at: timestamp [nullable],
        // Étiquettes de la cellule posées sur la fiche.
        tag_ids: array(text) [nullable, default: []],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "wellbeing_profiles_guildId_fkey",
        has_many: WellbeingProfileNote via profile_id as notes,
    },
    meta: {
        unique_together: [
            (guild_id, subject_user_id) as "wellbeing_profiles_guildId_subjectUserId_key",
        ],
    },
}
