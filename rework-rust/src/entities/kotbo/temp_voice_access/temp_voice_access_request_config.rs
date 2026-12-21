use runique::prelude::*;

model! {
    TempVoiceAccessRequestConfig,
    table: "temp_voice_access_request_configs",
    columns: camelCase,
    // Une seule configuration par serveur.
    pk: guild_id => Pk,
    {
        // Un salon verrouillé ou réservé affiche un bouton « Demander l'accès ».
        // Désactivé, le bouton n'apparaît jamais (comportement historique).
        enabled: bool [default: false],

        // Qui peut accepter ou refuser une demande : le propriétaire du salon
        // seul, ou le propriétaire et les rôles reconnus comme staff (isStaff).
        // OWNER | OWNER_AND_STAFF
        responders: text [default: "OWNER_AND_STAFF"],

        // Où le propriétaire est prévenu en priorité. Un repli automatique
        // s'enchaîne si ce choix échoue (MP fermés, salon dédié absent...) :
        // resolveNoticeChannel essaie déjà broadcastChannelId, puis logChannelId,
        // puis le salon système — la même cascade sert ici.
        // VOICE | DM | CHANNEL
        notify_via: text [default: "VOICE"],

        // Salon dédié utilisé quand `notifyVia` vaut "CHANNEL".
        notify_channel_id: text [nullable],

        // Minutes avant qu'une demande en attente expire d'elle-même. Une demande
        // expire aussi immédiatement si le salon disparaît (pas de ligne orpheline).
        request_expires_minutes: int [default: 10],

        // Minutes de silence imposées après un refus avant de pouvoir redemander
        // sur le même salon.
        deny_cooldown_minutes: int [default: 10],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "temp_voice_access_request_configs_guildId_fkey",
    },
}
