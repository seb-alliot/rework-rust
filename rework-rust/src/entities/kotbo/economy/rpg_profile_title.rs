use runique::prelude::*;

// Titre possédé par un joueur.
model! {
    RpgProfileTitle,
    table: "rpg_profile_titles",
    columns: camelCase,
    pk: id => Pk,
    {
        profile_id: Pk [required],
        title_id: Pk [required],
        obtained_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: RpgProfile via profile_id [cascade, cascade] as "rpg_profile_titles_profileId_fkey",
        belongs_to: RpgTitle via title_id [cascade, cascade] as "rpg_profile_titles_titleId_fkey",
    },
    meta: {
        unique_together: [
            (profile_id, title_id) as "rpg_profile_titles_profileId_titleId_key",
        ],
    },
}
