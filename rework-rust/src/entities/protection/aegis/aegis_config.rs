use runique::prelude::*;

model! {
    AegisConfig,
    table: "aegis_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        enabled: bool [default: false],

        // Partage des messages avec AegisAI pour entraîner son modèle (`save` de
        // /analyze). null = question jamais posée, ce qui vaut non.
        training_consent: bool [nullable],
        training_consent_by_id: text [nullable],
        training_consent_at: timestamp [nullable],
        // Dernier renvoi de tout l'historique du serveur pour l'entraînement
        // (lancé depuis la console admin) : état, curseurs de reprise, compteurs.
        training_sync: json_binary [nullable],
        // Every message older than `analyzedUntil` is scored, or planned in `historySync`.
        analyzed_until: timestamp [nullable],
        history_sync: json_binary [nullable],

        // Seuils en points de toxicité (0-100). Au-dessus de `autoThreshold`, le
        // bot agit seul ; entre les deux, le staff tranche.
        review_threshold: int [default: 80],
        auto_threshold: int [default: 95],
        // DELETE | DELETE_AND_WARN | DELETE_AND_TIMEOUT
        auto_action: text [default: "DELETE_AND_WARN"],
        // poids du warn sur l'échelle pondérée (0-3, 0 = rappel)
        warn_weight: int [default: 2],
        timeout_minutes: int [default: 10],
        notify_member: bool [default: true],
        // à défaut : salon de logs du serveur
        review_channel_id: text [nullable],

        // S'ajoutent aux exemptions d'AutoMod.
        exempt_channel_ids: array(text) [nullable, default: []],
        exempt_role_ids: array(text) [nullable, default: []],

        // Portée. Un salon de ticket reste noté si `analyzeTickets`, même hors portée.
        // messages des salons, interrupteur général
        analyze_messages: bool [default: true],
        // fils et posts de forum
        analyze_threads: bool [default: true],
        // salons textuels des vocaux
        analyze_voice_chats: bool [default: true],
        // false : staff et exemptions jamais envoyés à l'API
        analyze_exempt: bool [default: true],
        analyze_edits: bool [default: true],
        analyze_nicknames: bool [default: false],
        analyze_tickets: bool [default: true],
        // colère ou détresse forte de l'auteur → priorité HIGH
        ticket_priority_boost: bool [default: false],
        // One switch per model: moderation, mood and distress, topics per channel.
        analyze_toxicity: bool [default: true],
        analyze_emotions: bool [default: true],
        analyze_topics: bool [default: true],

        // Escalade : messages toxiques ou en colère d'au moins deux membres dans un
        // salon, sur une fenêtre courte → mode lent temporaire + alerte.
        conflict_enabled: bool [default: false],
        conflict_window_sec: int [default: 120],
        conflict_message_threshold: int [default: 4],
        conflict_slowmode_sec: int [default: 10],
        conflict_duration_min: int [default: 10],

        // Harcèlement : messages toxiques répétés d'un membre vers le même membre.
        harassment_enabled: bool [default: false],
        harassment_window_min: int [default: 30],
        harassment_threshold: int [default: 3],
        // ALERT | TIMEOUT
        harassment_action: text [default: "ALERT"],
        // Sur la durée, tous auteurs confondus (un groupe sur une personne) :
        // messages toxiques visant le même membre sur N jours → alerte au staff.
        harassment_long_days: int [default: 30],
        harassment_long_threshold: int [default: 5],

        // Détresse : tristesse ou peur très forte, sans toxicité. Alerte discrète
        // au staff, jamais de sanction.
        distress_enabled: bool [default: false],
        distress_threshold: int [default: 95],
        distress_channel_id: text [nullable],
        distress_cooldown_hours: int [default: 24],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "aegis_configs_guildId_fkey",
    },
}
