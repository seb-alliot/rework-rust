use runique::prelude::*;

// Annonce du Wrapped par le bot : réglage d'un serveur (activée, salon choisi) et journal de l'envoi. Une ligne par
// serveur. `status` : NONE (réglage seul) | PENDING | SENT | SKIPPED | FAILED. `sentChannelId` est écrit AVANT
// l'envoi : après un plantage, la reprise y cherche le message déjà posté avant de renvoyer.
model! {
    WrappedAnnouncement,
    table: "wrapped_announcements",
    pk: id => Pk,
    {
        guild_id: text [required, unique],
        enabled: bool [default: true],
        channel_id: text [nullable],
        status: text [default: "NONE"],
        attempts: int [default: 0],
        // Date de la dernière prise en charge : sert de comparer-échanger entre deux processus.
        claimed_at: timestamp_tz [nullable],
        sent_at: timestamp_tz [nullable],
        sent_channel_id: text [nullable],
        message_id: text [nullable],
        last_error: text [nullable],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [(status)],
    },
}
