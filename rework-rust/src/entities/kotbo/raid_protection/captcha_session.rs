use runique::prelude::*;

model! {
    CaptchaSession,
    table: "captcha_sessions",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],

        code: text [required],
        attempts: int [default: 0],
        // PENDING | VERIFIED | FAILED | EXPIRED
        status: text [default: "PENDING"],
        // IMAGE | VOICE
        mode: text [default: "IMAGE"],

        // Message du bot contenant l'image captcha (nettoyé après vérif)
        message_id: text [nullable],

        // Le membre attend son tour dans la file vocale : son chrono n'a pas démarré
        // et le cron d'expiration doit l'ignorer, sinon la file expulse les légitimes.
        awaiting_turn: bool [default: false],

        created_at: timestamp_tz [auto_now],
        expires_at: timestamp_tz [required],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, user_id, status),
            (status, expires_at),
        ],
    },
}
