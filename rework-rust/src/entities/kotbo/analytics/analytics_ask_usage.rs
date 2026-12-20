use runique::prelude::*;

// Questions Ctrl J posées par un serveur, par mois (quota du gratuit).
// shortcut: pas de relation Guild, une ligne orpheline par mois de serveur supprimé.
model! {
    AnalyticsAskUsage,
    table: "analytics_ask_usages",
    pk: id => Pk,
    {
        guild_id: text [required],
        // YYYY-MM
        month_key: text [required],
        count: int [default: 0],
    },
    meta: {
        unique_together: [(guild_id, month_key)],
    },
}
