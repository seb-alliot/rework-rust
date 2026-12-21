use runique::prelude::*;

// Rôles d'un membre au moment de son départ, rendus à son retour puis supprimés.
model! {
    MemberRoleSnapshot,
    table: "member_role_snapshots",
    columns: camelCase,
    pk: (guild_id, user_id),
    {
        guild_id: text [required],
        user_id: text [required],
        role_ids: array(text) [nullable],
        left_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "member_role_snapshots_guildId_fkey",
    },
    meta: {
        indexes: [
            (left_at) as "member_role_snapshots_leftAt_idx",
        ],
    },
}
