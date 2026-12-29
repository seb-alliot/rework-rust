use runique::prelude::*;

// The keys of AI a server entrusts to Kotbo.
model! {
    GuildAiKey,
    table: "guild_ai_keys",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        label: text [required],
        provider: text [default: "anthropic"],
        // The model asked for. Empty for Anthropic: Kotbo picks its own.
        model: text [nullable],
        // Encrypted, never sent back to the dashboard.
        key_enc: text [required],
        hourly_limit: int [default: 300],
        // 0 = no monthly limit.
        monthly_limit: int [default: 0],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "guild_ai_keys_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id) as "guild_ai_keys_guildId_idx",
        ],
    },
}
