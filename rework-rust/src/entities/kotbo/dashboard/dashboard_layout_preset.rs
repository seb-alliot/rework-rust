use runique::prelude::*;

// Presets de disposition Bento - sauvegardés par utilisateur, partageables
model! {
    DashboardLayoutPreset,
    table: "dashboard_layout_presets",
    pk: id => Pk,
    {
        guild_id: text [required],
        // Discord userId du créateur
        creator_id: text [required],

        name: text [required],
        description: text [nullable, default: ""],
        // Array<LayoutItem>
        layout: json [required],
        is_public: bool [default: false],
        // Token unique pour import par URL
        share_token: text [nullable, unique],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [(guild_id, creator_id)],
    },
}
