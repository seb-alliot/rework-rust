use runique::prelude::*;

// Titre possédé par un joueur.
model! {
    RpgProfileTitle,
    table: "rpg_profile_titles",
    pk: id => Pk,
    {
        profile_id: Pk [required],
        title_id: Pk [required],
        obtained_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: RpgProfile via profile_id [cascade],
        belongs_to: RpgTitle via title_id [cascade],
    },
    meta: {
        unique_together: [(profile_id, title_id)],
    },
}
