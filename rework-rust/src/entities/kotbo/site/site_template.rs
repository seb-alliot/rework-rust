use runique::prelude::*;

// Modèle de site partagé dans la galerie : thème, menu et pages (textes
// remplacés par des textes d'exemple, blocs de modules remis à leurs réglages
// par défaut). Publication directe ; masqué d'office au-delà de 5 signalements.
// Les images restent celles du site d'origine et sont copiées vers le site
// qui applique le modèle.
model! {
    SiteTemplate,
    table: "site_templates",
    pk: id => Pk,
    {
        name: text [required],
        description: text [nullable],
        // general | gaming | rp | esport | etude | autre
        category: text [default: "general"],
        lang: text [default: "fr"],

        author_guild_id: text [required],
        author_user_id: text [required],
        source_site_id: text [nullable],

        theme: text [required],
        theme_settings: json [default: "{}"],
        // [{ label, pageKey? , section? }]
        navigation: json [default: "[]"],
        // [{ key, title, slug, content, isHome, inNav }]
        pages: json [default: "[]"],

        uses: int [default: 0],
        reporter_ids: json [default: "[]"],
        hidden: bool [default: false],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    meta: {
        indexes: [
            (hidden, uses),
            (author_guild_id),
        ],
    },
}
