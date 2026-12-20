use runique::prelude::*;

// Rôles d'un membre au moment de son départ, rendus à son retour puis supprimés.
model! {
    MemberRoleSnapshot,
    table: "member_role_snapshots",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        role_ids: json [default: "[]"],
        left_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, user_id)],
        indexes: [(left_at)],
    },
}
