use runique::prelude::*;

// Membre en quarantaine. Les rôles retirés à l'entrée sont rendus à la levée ;
// la ligne survit à un départ pour reposer le rôle si le membre revient.
model! {
    MemberJail,
    table: "member_jails",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        sanction_id: text [nullable],
        // MANUAL | SERVER_TAG | ACCOUNT_AGE | DISCORD_QUARANTINE | HONEYPOT | VISION | TAG_AUTOMOD
        source: text [default: "MANUAL"],
        role_ids: json [default: "[]"],
        reason: text [nullable],
        // null = jusqu'à levée manuelle (ou disparition de la cause pour SERVER_TAG
        // et DISCORD_QUARANTINE).
        release_at: timestamp_tz [nullable],
        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, user_id)],
        indexes: [
            (release_at),
            (guild_id, source),
        ],
    },
}
