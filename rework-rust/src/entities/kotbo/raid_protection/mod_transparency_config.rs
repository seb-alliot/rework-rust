use runique::prelude::*;

// Moderation transparency: periodic recap and public modlog.
model! {
    ModTransparencyConfig,
    table: "mod_transparency_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        recap_enabled: bool [default: false],
        recap_channel_id: text [nullable],
        // weekly | monthly
        recap_frequency: text [default: "weekly"],
        // 0 = Sunday
        recap_weekday: int [default: 1],
        recap_month_day: int [default: 1],
        // Local time of the guild
        recap_hour: int [default: 18],
        recap_next_run_at: timestamp [nullable],

        modlog_enabled: bool [default: false],
        modlog_channel_id: text [nullable],
        // Empty = all. WARN | TIMEOUT | KICK | BAN | TEMP_BAN | SOFTBAN | JAIL
        modlog_types: array(text) [nullable, default: []],
        // Empty = all. MANUAL | AUTOMOD | ANTISPAM | ANTISCAM | ANTIRAID | AI | OTHER
        modlog_sources: array(text) [nullable, default: []],
        // Reason shown for manual sanctions only, links removed
        modlog_show_reason: bool [default: false],
        modlog_show_moderator: bool [default: false],

        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "mod_transparency_configs_guildId_fkey",
    },
    meta: {
        indexes: [
            (recap_enabled, recap_next_run_at) as "mod_transparency_configs_recapEnabled_recapNextRunAt_idx",
        ],
    },
}
