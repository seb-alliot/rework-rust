use runique::prelude::*;

model! {
    SecurityVerification,
    table: "security_verifications",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        VerificationStatus as "VerificationStatus": [
            Pending = "PENDING",
            Verified = "VERIFIED",
            Flagged = "FLAGGED",
            Expired = "EXPIRED",
        ],
        VerificationLevel as "VerificationLevel": [
            Link = "LINK",
            Low = "LOW",
            Medium = "MEDIUM",
            High = "HIGH",
        ],
        VerificationFallbackKind as "VerificationFallbackKind": [
            Thread = "THREAD",
            Ticket = "TICKET",
        ],
    },
    {
        guild_id: text [required],
        user_id: text [required],
        token: text [required, unique],

        status: choice [enum(VerificationStatus), default: "PENDING"],
        level: choice [enum(VerificationLevel), default: "HIGH"],
        appeal_id: text [nullable],
        ip_address: text [nullable],
        device_info: json_binary [nullable],
        verified_discord_id: text [nullable],
        verified_at: timestamp [nullable],

        email: text [nullable],
        connections: json_binary [nullable],
        guilds: json_binary [nullable],
        user_fetched: json_binary [nullable],

        duplicate_detected: bool [default: false],
        duplicate_user_id: text [nullable],
        duplicate_evidence: json_binary [nullable],

        // Salon de repli créé quand le MP n'a pas pu être délivré (thread privé ou ticket)
        fallback_channel_id: text [nullable],
        fallback_kind: choice [enum(VerificationFallbackKind), nullable],

        created_at: timestamp [auto_now],
        expires_at: timestamp [required],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "security_verifications_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, user_id) as "security_verifications_guildId_userId_idx",
            (token) as "security_verifications_token_idx",
            (guild_id, status) as "security_verifications_guildId_status_idx",
            (expires_at) as "security_verifications_expiresAt_idx",
            (appeal_id) as "security_verifications_appealId_idx",
        ],
    },
}
