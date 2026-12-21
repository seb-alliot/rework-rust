use runique::prelude::*;

// Réglages d'un type de drop pour un serveur (une ligne par ressource).
//
// Table dédiée plutôt que colonnes sur `guilds` : quatre ressources multipliées
// par trois modes de ramassage feraient une trentaine de colonnes de plus sur
// une table déjà large, et l'ajout d'une cinquième ressource se ferait ici par
// une simple ligne au lieu d'une migration de schéma.
model! {
    DropConfig,
    table: "drop_configs",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // XP | RPG_XP | CLAN_POINTS | COINS | RPG_ITEM
        kind: text [required, column: "type"],

        enabled: bool [default: false],
        // Objets pouvant tomber et leur part du tirage : `[{ itemId, weight }]`, le poids
        // en pourcentage. Vide, aucun drop n'est publié : mieux vaut pas de drop qu'un
        // message annonçant ce que rien ne peut verser. Rien n'est tiré dans tout le
        // catalogue, le serveur liste ce qu'il accepte et à quelle fréquence.
        items: json_binary [default: "[]"],
        // Salon de publication. Vide = salon par défaut des réglages globaux.
        channel_id: text [nullable],

        // Écart **moyen** entre deux drops, en minutes. L'heure réelle est tirée
        // entre la moitié et une fois et demie cet intervalle : un drop prévisible
        // se fait camper par les mêmes membres à chaque fois.
        interval_minutes: int [default: 360],

        // Attente d'activité : un drop dû ne part que si son salon a reçu au moins
        // ce nombre de messages de membres sur les `activityWindowMinutes` dernières
        // minutes, avec au plus un intervalle de retard. `0` = pas de condition.
        activity_min_messages: int [default: 0],
        activity_window_minutes: int [default: 15],

        // Mode « premier arrivé » : un seul gagnant.
        first_enabled: bool [default: true],
        first_min_amount: int [default: 50],
        first_max_amount: int [default: 250],

        // Mode « course » : les N premiers, chacun touchant le montant annoncé.
        race_enabled: bool [default: false],
        race_winner_count: int [default: 3],
        race_min_amount: int [default: 25],
        race_max_amount: int [default: 125],

        // Mode « fenêtre » : ouvert à tous pendant une durée donnée, jamais moins
        // de cinq minutes (plancher appliqué à la lecture, voir `@kotbo/shared`).
        window_enabled: bool [default: false],
        window_duration_minutes: int [default: 10],
        window_min_amount: int [default: 15],
        window_max_amount: int [default: 60],

        // Prochaine apparition planifiée. Retirée du futur à chaque publication,
        // puis retirée au sort pour la suivante.
        next_drop_at: timestamp [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],

        // Balayage du cycle : les types actifs dont l'heure est passée.
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "drop_configs_guildId_fkey",
        has_many: Drop via config_id as drops,
    },
    meta: {
        unique_together: [
            (guild_id, kind) as "drop_configs_guildId_type_key",
        ],
        indexes: [
            (enabled, next_drop_at) as "drop_configs_enabled_nextDropAt_idx",
        ],
    },
}
