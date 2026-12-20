use runique::prelude::*;

// Une page par fonctionnalite, sur le modele des pages par plugin de MEE6 :
// `/fonctionnalites/<slugFr>` et `/en/features/<slugEn>` sur kotbo.fr.
// Redigees depuis la console admin du dashboard, lues par le site vitrine au
// moment de son build (`GET /api/public/feature-pages`) : le site reste
// statique, et chaque page sort prerendue, donc indexable.
model! {
    FeaturePage,
    table: "feature_pages",
    pk: id => Pk,
    {
        // Cle stable : celle du module (`MODULE_REGISTRY`) quand la page en decrit
        // un, sinon une cle libre. Sert a ne pas recreer une page a l'import.
        key: text [required, unique],
        slug_fr: text [required, unique],
        slug_en: text [required, unique],
        // Noms des modules du catalogue de kotbo.fr (FR et EN) qui menent a la page.
        modules: json [default: "[]"],
        // `{ fr: FeaturePageText, en: FeaturePageText }`, forme validee par
        // `featurePageService.ts`. Un brouillon peut etre incomplet, une page
        // publiee non.
        content: json [required],
        published: bool [default: false],
        position: int [default: 0],
        updated_by: text [nullable],
        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    meta: {
        indexes: [(published, position)],
    },
}
