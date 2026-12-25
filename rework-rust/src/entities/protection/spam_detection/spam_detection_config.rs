use runique::prelude::*;

model! {
    SpamDetectionConfig,
    table: "spam_detection_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        enabled: bool [default: false],

        // Mode observation : les scores sont calculés et journalisés, aucune action
        // n'est appliquée. C'est le mode de calibration, à garder quelques semaines.
        shadow_mode: bool [default: true],

        // ── Paliers d'action (score 0-100) ─────────────────────────────────────────
        // En dessous de ce score, rien n'est même journalisé (bruit de fond).
        log_threshold: int [default: 30],
        delete_threshold: int [default: 55],
        // Suppression + exclusion temporaire.
        timeout_threshold: int [default: 75],
        // Suppression + bannissement. 101 = jamais (désactivé).
        ban_threshold: int [default: 95],

        timeout_minutes: int [default: 60],

        // Public message posted when the engine sanctions (null = default text).
        public_message_enabled: bool [default: false],
        public_message: text [nullable],

        // Salon recevant les alertes du moteur (fallback : salon de logs).
        alert_channel_id: text [nullable],

        // ── Exemptions ─────────────────────────────────────────────────────────────
        bypass_role_ids: array(text) [nullable, default: []],
        bypass_channel_ids: array(text) [nullable, default: []],

        // ── Activation par signal ──────────────────────────────────────────────────
        // Message conséquent posté sans aucun événement de frappe préalable.
        // Un client Discord réel émet toujours `typingStart` ; les scripts non.
        typing_signal_enabled: bool [default: true],
        // Gros message envoyé après une frappe bien trop courte pour l'avoir écrit :
        // copier-coller, le geste du spammeur manuel qui recopie la même arnaque.
        paste_signal_enabled: bool [default: true],
        // Même contenu diffusé dans plusieurs salons en quelques secondes.
        cross_channel_enabled: bool [default: true],
        // Répétition quasi identique dans l'historique récent du membre.
        duplicate_enabled: bool [default: true],
        // Cadence inhumaine (débit, régularité des intervalles).
        cadence_enabled: bool [default: true],
        // Combinaisons de contenu (lien + mentions, @everyone, obfuscation unicode).
        content_enabled: bool [default: true],
        // Score de confiance (ancienneté, activité, rôles) en atténuation.
        trust_enabled: bool [default: true],

        // ── Réglages fins ──────────────────────────────────────────────────────────
        // Fenêtre d'observation du comportement récent d'un membre.
        window_seconds: int [default: 30],
        // Nombre de salons distincts au-delà duquel la diffusion devient un signal.
        cross_channel_threshold: int [default: 3],
        // Similarité (0-1) au-delà de laquelle deux messages sont « quasi identiques ».
        duplicate_similarity: float [default: 0.85],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "spam_detection_configs_guildId_fkey",
    },
}
