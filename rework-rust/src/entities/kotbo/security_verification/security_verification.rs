use runique::prelude::*;

model! {
    SecurityVerification,
    table: "security_verifications",
    pk: id => Pk,
    enums: {
        VerificationStatus: [
            Pending = "PENDING",
            Verified = "VERIFIED",
            Flagged = "FLAGGED",
            Expired = "EXPIRED",
        ],
        SecurityVerificationVerificationLevel: [
            Link = "LINK",
            Low = "LOW",
            Medium = "MEDIUM",
            High = "HIGH",
        ],
        VerificationFallbackKind: [
            Thread = "THREAD",
            Ticket = "TICKET",
        ],
    },
    {
        guild_id: text [required],
        user_id: text [required],
        token: text [required, unique],

        status: choice [enum(VerificationStatus), default: "PENDING"],
        level: choice [enum(SecurityVerificationVerificationLevel), default: "HIGH"],
        appeal_id: text [nullable],
        ip_address: text [nullable],
        device_info: json [nullable],
        verified_discord_id: text [nullable],
        verified_at: timestamp_tz [nullable],

        email: text [nullable],
        connections: json [nullable],
        guilds: json [nullable],
        user_fetched: json [nullable],

        duplicate_detected: bool [default: false],
        duplicate_user_id: text [nullable],
        duplicate_evidence: json [nullable],

        // Salon de repli créé quand le MP n'a pas pu être délivré (thread privé ou ticket)
        fallback_channel_id: text [nullable],
        fallback_kind: choice [enum(VerificationFallbackKind), nullable],

        created_at: timestamp_tz [auto_now],
        expires_at: timestamp_tz [required],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, user_id),
            (token),
            (guild_id, status),
            (expires_at),
            (appeal_id),
        ],
    },
}
