use runique::prelude::*;

// Panneau Discord « statut des recrutements » : une ligne par formulaire de
// recrutement (OPEN/CLOSED) et un bouton pour postuler aux postes ouverts.
// Re-rendu a chaque ouverture ou fermeture d'un de ses postes.
model! {
    RecruitmentPanel,
    table: "recruitment_panels",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        channel_id: text [required],
        message_id: text [nullable],
        title: text [required],
        // Formulaires (CustomForm isRecruitment) affiches, dans l'ordre.
        form_ids: array(text) [nullable, default: []],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "recruitment_panels_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id) as "recruitment_panels_guildId_idx",
        ],
    },
}
