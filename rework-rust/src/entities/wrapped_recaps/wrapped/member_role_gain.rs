use runique::prelude::*;

// Rôles Discord reçus : les rôles actuels sont connus, pas la date de leur obtention.
model! {
    MemberRoleGain,
    table: "member_role_gains",
    columns: camelCase,
    pk: (guild_id, user_id, role_id, date_key),
    {
        guild_id: text [required],
        user_id: text [required],
        role_id: text [required],
        // YYYY-MM-DD
        date_key: text [required],
        gains: int [default: 0],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "member_role_gains_guildId_fkey",
    },
    meta: {
        indexes: [
            (user_id) as "member_role_gains_userId_idx",
            (date_key) as "member_role_gains_dateKey_idx",
        ],
    },
}
