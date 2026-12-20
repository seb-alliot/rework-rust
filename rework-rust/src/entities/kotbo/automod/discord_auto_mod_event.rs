use runique::prelude::*;

// Un déclenchement de l'AutoMod natif de Discord (règles Kotbo ou règles du serveur).
// Sans relation Guild : simple journal, purgé par ancienneté.
model! {
    DiscordAutoModEvent,
    table: "discord_automod_events",
    pk: id => Pk,
    {
        guild_id: text [required],
        rule_id: text [required],
        rule_name: text [required],
        // AutoModerationRuleTriggerType de discord.js
        trigger_type: int [required],
        // BLOCK | ALERT | TIMEOUT
        action: text [required],
        user_id: text [required],
        channel_id: text [nullable],
        // Mot-clé ou motif qui a déclenché la règle
        keyword: text [nullable],
        // Extrait du message (500 car. max)
        content: text [nullable],
        // true = règle créée par Kotbo
        managed: bool [default: false],

        created_at: timestamp_tz [auto_now],
    },
    meta: {
        indexes: [
            (guild_id, created_at),
            (guild_id, user_id, created_at),
            (guild_id, rule_id, created_at),
        ],
    },
}
