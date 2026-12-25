use runique::prelude::*;

// Membre en quarantaine. Les rôles retirés à l'entrée sont rendus à la levée ;
// la ligne survit à un départ pour reposer le rôle si le membre revient.
model! {
    MemberJail,
    table: "member_jails",
    columns: camelCase,
    pk: (guild_id, user_id),
    {
        guild_id: text [required],
        user_id: text [required],
        sanction_id: text [nullable],
        // MANUAL | SERVER_TAG | ACCOUNT_AGE | DISCORD_QUARANTINE | HONEYPOT | VISION | TAG_AUTOMOD
        source: text [default: "MANUAL"],
        role_ids: array(text) [nullable, default: []],
        reason: text [nullable],
        // null = jusqu'à levée manuelle (ou disparition de la cause pour SERVER_TAG
        // et DISCORD_QUARANTINE).
        release_at: timestamp [nullable],
        // Padlock set in the nickname, and the nickname before it (null = none).
        nick_locked: bool [default: false],
        nick_before: text [nullable],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "member_jails_guildId_fkey",
    },
    meta: {
        indexes: [
            (release_at) as "member_jails_releaseAt_idx",
            (guild_id, source) as "member_jails_guildId_source_idx",
        ],
    },
}
