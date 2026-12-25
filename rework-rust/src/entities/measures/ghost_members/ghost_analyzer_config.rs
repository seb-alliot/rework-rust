use runique::prelude::*;

model! {
    GhostAnalyzerConfig,
    table: "ghost_analyzer_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        enabled: bool [default: false],

        // ── Seuils de classification ───────────────────────────────────────────────
        // Aucune activité (texte, vocal, réaction, dashboard) depuis N jours → INACTIVE
        inactive_days: int [default: 60],
        // 0 message texte mais vocal/réaction dans les N derniers jours → SPECTATOR
        spectator_window_days: int [default: 30],
        // Période de grâce : un membre arrivé depuis moins de N jours reste NEW
        grace_period_days: int [default: 30],

        // ── Garde-fous de prunage ──────────────────────────────────────────────────
        // Un membre protégé n'apparaît jamais comme éligible à l'expulsion, quel que
        // soit son statut d'activité.
        // rôles staff + permissions de modération
        protect_staff: bool [default: true],
        // premiumSince non nul
        protect_boosters: bool [default: true],
        // VIP, partenaires, donateurs…
        protected_role_ids: array(text) [nullable, default: []],

        // Nombre maximum de membres expulsables en un seul run (sécurité anti-dérapage)
        max_prune_batch: int [default: 50],

        // Motif par défaut inscrit dans l'audit log Discord lors d'un prunage
        prune_reason: text [default: "Nettoyage des membres inactifs"],

        last_computed_at: timestamp [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "ghost_analyzer_configs_guildId_fkey",
    },
}
