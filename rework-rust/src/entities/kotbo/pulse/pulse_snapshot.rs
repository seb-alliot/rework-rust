use runique::prelude::*;

model! {
    PulseSnapshot,
    table: "pulse_snapshots",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // YYYY-MM-DD
        date_key: text [required],

        // Score global 0-100
        score: int [default: 50],

        // Sous-scores par catégorie (0-100)
        activity_score: int [default: 50],
        moderation_score: int [default: 50],
        growth_score: int [default: 50],
        engagement_score: int [default: 50],
        health_score: int [default: 50],

        // Métriques brutes utilisées pour le calcul
        total_messages: int [default: 0],
        total_voice_minutes: int [default: 0],
        active_members: int [default: 0],
        total_members: int [default: 0],
        members_joined: int [default: 0],
        members_left: int [default: 0],
        sanctions_count: int [default: 0],
        tickets_resolved: int [default: 0],
        tickets_open: int [default: 0],
        channels_healthy: int [default: 0],
        channels_unhealthy: int [default: 0],

        // Tendance par rapport à la veille
        // UP, DOWN, STABLE
        trend: text [default: "STABLE"],
        trend_delta: int [default: 0],

        // Alertes générées. `code` + `params` permettent de traduire côté client ;
        // `message` est le rendu français figé, conservé comme repli.
        // [{ type, code, severity, params?, message }]
        alerts: json_binary [nullable],

        // Version du modèle de calcul. Un snapshot plus ancien que le modèle en
        // vigueur est recalculé par le cron : l'historique reste comparable.
        model_version: int [default: 1],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],

        // `@@unique([guildId, dateKey])` crée déjà l'index B-tree correspondant :
        // un `@@index` sur les mêmes colonnes ne servait qu'à ralentir les écritures.
        // Comparaison aux serveurs de même taille sur un même jour.
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "pulse_snapshots_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, date_key) as "pulse_snapshots_guildId_dateKey_key",
        ],
        indexes: [
            (date_key, total_members) as "pulse_snapshots_dateKey_totalMembers_idx",
        ],
    },
}
