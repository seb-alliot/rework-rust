use runique::prelude::*;

// Annonce du Wrapped par le bot : réglage d'un serveur (activée, salon choisi) et journal de l'envoi. Une ligne par
// serveur. `status` : NONE (réglage seul) | PENDING | SENT | SKIPPED | FAILED. `sentChannelId` est écrit AVANT
// l'envoi : après un plantage, la reprise y cherche le message déjà posté avant de renvoyer.
model! {
    WrappedAnnouncement,
    table: "wrapped_announcements",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        enabled: bool [default: true],
        channel_id: text [nullable],
        status: text [default: "NONE"],
        attempts: int [default: 0],
        // Date de la dernière prise en charge : sert de comparer-échanger entre deux processus.
        claimed_at: timestamp [nullable],
        sent_at: timestamp [nullable],
        sent_channel_id: text [nullable],
        message_id: text [nullable],
        last_error: text [nullable],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "wrapped_announcements_guildId_fkey",
    },
    meta: {
        indexes: [
            (status) as "wrapped_announcements_status_idx",
        ],
    },
}
