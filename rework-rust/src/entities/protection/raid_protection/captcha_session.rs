use runique::prelude::*;

model! {
    CaptchaSession,
    table: "captcha_sessions",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],

        code: text [required],
        attempts: int [default: 0],
        // PENDING | VERIFIED | FAILED | EXPIRED
        status: text [default: "PENDING"],
        // IMAGE | KEYPAD | VOICE
        mode: text [default: "IMAGE"],

        // Message du bot contenant l'image captcha (nettoyé après vérif)
        message_id: text [nullable],

        // Keypad captcha: symbols in the order of the buttons, and current input.
        keypad: text [nullable],
        input: text [default: ""],

        // Le membre attend son tour dans la file vocale : son chrono n'a pas démarré
        // et le cron d'expiration doit l'ignorer, sinon la file expulse les légitimes.
        awaiting_turn: bool [default: false],
        // Member sent back to the captcha: roles taken, given back on success.
        reverify: bool [default: false],
        held_role_ids: array(text) [nullable, default: []],

        created_at: timestamp [auto_now],
        expires_at: timestamp [required],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "captcha_sessions_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, user_id, status) as "captcha_sessions_guildId_userId_status_idx",
            (status, expires_at) as "captcha_sessions_status_expiresAt_idx",
        ],
    },
}
