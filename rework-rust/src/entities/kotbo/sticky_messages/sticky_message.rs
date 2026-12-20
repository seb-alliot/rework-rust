use runique::prelude::*;

model! {
    StickyMessage,
    table: "sticky_messages",
    pk: id => Pk,
    {
        guild_id: text [required],
        // Un seul sticky par salon : c'est la clé fonctionnelle du module.
        channel_id: text [required],

        enabled: bool [default: true],

        // Contenu texte. Supporte les placeholders ({server}, {membres}, ...).
        content: text [default: ""],

        // ── Rendu embed (optionnel) ────────────────────────────────────────────────
        embed_enabled: bool [default: false],
        embed_title: text [nullable],
        embed_color: text [default: "#5865F2"],

        // ── Payload Discord brut (optionnel) ───────────────────────────────────────
        // Active `jsonPayload` à la place du texte et de l'embed : contenu, embeds
        // et composants tels que l'API Discord les attend.
        json_enabled: bool [default: false],
        json_payload: text [nullable],

        // ── Identité personnalisée via webhook (optionnel) ─────────────────────────
        // Publie par un webhook du salon, sous le nom et l'avatar choisis.
        // Demande la permission Gérer les webhooks.
        webhook_enabled: bool [default: false],
        webhook_name: text [nullable],
        webhook_avatar_url: text [nullable],
        webhook_id: text [nullable],
        // Jeton scellé (utils/secretBox) : il permet d'écrire dans le salon.
        webhook_token: text [nullable],

        // ── Politique de renvoi ────────────────────────────────────────────────────
        // Nombre de messages postés dans le salon avant que le sticky ne soit renvoyé.
        message_threshold: int [default: 5],
        // Délai plancher entre deux renvois, quelle que soit l'activité. Protège des
        // rate limits Discord quand un salon s'emballe.
        cooldown_seconds: int [default: 10],
        // Renvoi après inactivité : le sticky revient `idleRepostMinutes` après le
        // dernier message du salon, à la place du seuil. 0 = désactivé.
        idle_repost_minutes: int [default: 0],

        // ── État d'exécution ───────────────────────────────────────────────────────
        // Dernier message envoyé par le bot, à supprimer avant le prochain renvoi.
        last_message_id: text [nullable],
        last_posted_at: timestamp_tz [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, channel_id)],
        indexes: [(guild_id)],
    },
}
