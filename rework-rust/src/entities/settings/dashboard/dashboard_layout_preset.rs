use runique::prelude::*;

// Presets de disposition Bento - sauvegardés par utilisateur, partageables
model! {
    DashboardLayoutPreset,
    table: "dashboard_layout_presets",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // Discord userId du créateur
        creator_id: text [required],

        name: text [required],
        description: text [nullable, default: ""],
        // Array<LayoutItem>
        layout: json_binary [required],
        is_public: bool [default: false],
        // Token unique pour import par URL
        share_token: text [nullable, unique],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "dashboard_layout_presets_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, creator_id) as "dashboard_layout_presets_guildId_creatorId_idx",
        ],
    },
}
