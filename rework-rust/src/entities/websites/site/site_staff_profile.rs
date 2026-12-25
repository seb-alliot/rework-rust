use runique::prelude::*;

// Ce que chaque membre du staff règle lui-même pour la page Équipe.
model! {
    SiteStaffProfile,
    table: "site_staff_profiles",
    columns: camelCase,
    pk: (guild_id, user_id),
    {
        guild_id: text [required],
        user_id: text [required],
        bio: text [nullable],
        hidden: bool [default: false],

        updated_at: timestamp [auto_now_update],
    },
}
