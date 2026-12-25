use runique::prelude::*;

// Disposition des onglets de la fiche membre selon le rôle du staff qui la
// consulte : la première règle (par position) dont un rôle correspond s'applique.
model! {
    MemberCaseLayout,
    table: "member_case_layouts",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        position: int [default: 0],
        role_ids: array(text) [nullable, default: []],
        tab_order: array(text) [nullable, default: []],
        hidden_tabs: array(text) [nullable, default: []],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "member_case_layouts_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, position) as "member_case_layouts_guildId_position_idx",
        ],
    },
}
