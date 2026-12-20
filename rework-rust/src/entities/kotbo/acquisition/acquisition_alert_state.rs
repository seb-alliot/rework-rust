use runique::prelude::*;

// Mémoire des alertes commerciales.
//
// Sans elle, une alerte de churn se répéterait à chaque passage du cron tant
// que le seuil reste franchi - et une alerte qui se répète est une alerte
// qu'on finit par ignorer.
model! {
    AcquisitionAlertState,
    table: "acquisition_alert_states",
    // Identifiant de l'alerte : `churn-rate`, `past-due:<guildId>`…
    pk: key => Pk,
    {
        last_fired_at: timestamp_tz [required],
        // Valeur au moment du déclenchement, pour n'alerter à nouveau que si la
        // situation s'est réellement aggravée.
        last_value: float [nullable],
    },
}
