use runique::prelude::*;

// Disposition des onglets de la fiche membre selon le rôle du staff qui la
// consulte : la première règle (par position) dont un rôle correspond s'applique.
model! {
    MemberCaseLayout,
    table: "member_case_layouts",
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        position: int [default: 0],
        role_ids: json [default: "[]"],
        tab_order: json [default: "[]"],
        hidden_tabs: json [default: "[]"],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [(guild_id, position)],
    },
}
