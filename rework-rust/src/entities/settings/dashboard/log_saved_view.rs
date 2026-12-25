use runique::prelude::*;

// Saved view of the logs page (filters and period). A link never replaces the
// access check of the guild.
model! {
    LogSavedView,
    table: "log_saved_views",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        owner_id: text [required],
        owner_name: text [default: ""],
        name: text [required],
        // private | team | link
        visibility: text [default: "private"],
        share_token: text [nullable, unique],
        // staff | discord
        source: text [default: "staff"],
        preset: text [default: ""],
        filters: json_binary [required],
        period: json_binary [required],
        day: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "log_saved_views_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, visibility) as "log_saved_views_guildId_visibility_idx",
            (guild_id, owner_id) as "log_saved_views_guildId_ownerId_idx",
        ],
    },
}
