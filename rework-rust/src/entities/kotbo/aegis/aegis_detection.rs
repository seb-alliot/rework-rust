use runique::prelude::*;

// Ce que le module a relevé : message toxique, harcèlement, escalade, détresse.
model! {
    AegisDetection,
    table: "aegis_detections",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        channel_id: text [required],
        message_id: text [nullable],
        author_id: text [required],
        // Membre visé : auteur du message auquel on répond, ou unique mention.
        target_user_id: text [nullable],

        // TOXIC | HARASSMENT | CONFLICT | DISTRESS
        kind: text [required],
        // MESSAGE | EDIT | NICKNAME | TICKET
        source: text [default: "MESSAGE"],

        toxicity: float [nullable],
        emotion: text [nullable],
        emotion_score: float [nullable],
        // Extrait du message, effacé à l'échéance de la rétention des logs.
        excerpt: text [nullable],

        // NONE | REVIEW | DELETE | WARN | TIMEOUT | SLOWMODE | NICKNAME_RESET | ALERT
        action: text [default: "NONE"],
        // PENDING | CONFIRMED | DISMISSED | AUTO
        status: text [default: "PENDING"],
        // Analysé trop tard pour agir seul : passé en revue au lieu d'être supprimé.
        late: bool [default: false],

        sanction_id: text [nullable],
        // Transcription du salon autour du message, prise avant tout retrait :
        // jointe en preuve à la sanction et à la carte du staff.
        evidence_url: text [nullable],
        // Escalade : mode lent posé par le module, à lever à `restoreAt` en
        // remettant `previousSlowmode` (survit à un redémarrage du bot).
        previous_slowmode: int [nullable],
        restore_at: timestamp [nullable],
        restored_at: timestamp [nullable],
        alert_channel_id: text [nullable],
        alert_message_id: text [nullable],
        reviewed_by_id: text [nullable],
        reviewed_at: timestamp [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "aegis_detections_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, created_at) as "aegis_detections_guildId_createdAt_idx",
            (guild_id, status, created_at) as "aegis_detections_guildId_status_createdAt_idx",
            (guild_id, target_user_id, created_at) as "aegis_detections_guildId_targetUserId_createdAt_idx",
            (guild_id, author_id, created_at) as "aegis_detections_guildId_authorId_createdAt_idx",
            (restore_at) as "aegis_detections_restoreAt_idx",
        ],
    },
}
