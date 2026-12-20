use runique::prelude::*;

// Rôles Discord reçus : les rôles actuels sont connus, pas la date de leur obtention.
model! {
    MemberRoleGain,
    table: "member_role_gains",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        role_id: text [required],
        // YYYY-MM-DD
        date_key: text [required],
        gains: int [default: 0],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, user_id, role_id, date_key)],
        indexes: [
            (user_id),
            (date_key),
        ],
    },
}
