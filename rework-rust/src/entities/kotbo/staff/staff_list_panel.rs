use runique::prelude::*;

// Panneau Discord listant le staff par grade (« ## grade » puis « - @membre »).
// Re-rendu par un balayage periodique ; `renderHash` evite d'editer un
// message dont le contenu n'a pas change.
model! {
    StaffListPanel,
    table: "staff_list_panels",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        channel_id: text [required],
        message_id: text [nullable],
        title: text [required],
        // Restreint aux grades d'une hierarchie. Vide = grades principaux de tout le staff.
        hierarchy_id: text [nullable],
        render_hash: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "staff_list_panels_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id) as "staff_list_panels_guildId_idx",
        ],
    },
}
