use runique::prelude::*;

// Instantané quotidien agrégé, conservé sans limite de durée.
//
// Une table pour tous les axes plutôt qu'une par axe, et un `Json` pour les
// compteurs plutôt qu'une colonne par métrique : ajouter un axe de découpage
// ou une métrique ne demande alors aucune migration. Le compromis est assumé -
// on perd le typage fort sur `metrics`, on gagne un schéma qui ne bouge pas à
// chaque question nouvelle posée aux données.
//
// Ne porte aucun identifiant : c'est ce qui permet de le garder indéfiniment
// quand le journal détaillé, lui, est purgé à treize mois.
model! {
    AnalyticsDailySnapshot,
    table: "analytics_daily_snapshots",
    columns: camelCase,
    pk: id => Pk,
    {
        // YYYY-MM-DD, dans le fuseau Europe/Paris. Le process tourne en UTC : sans
        // fuseau de référence explicite, la frontière d'un jour se déplacerait deux
        // fois par an.
        date_key: text [required],

        // Axe de découpage, cf. `ANALYTICS_DIMENSIONS`.
        dimension: text [required],
        // Valeur dans cet axe (`PRO`, `1k-10k`, `google`…). Chaîne vide pour `global`.
        bucket: text [required],

        // Compteurs du jour pour ce découpage : serveurs, arrivées, départs, MRR,
        // encaissé, essais, conversions.
        metrics: json_binary [required],

        created_at: timestamp [auto_now],
    },
    meta: {
        unique_together: [
            (date_key, dimension, bucket) as "analytics_daily_snapshots_dateKey_dimension_bucket_key",
        ],
        indexes: [
            (dimension, date_key) as "analytics_daily_snapshots_dimension_dateKey_idx",
        ],
    },
}
