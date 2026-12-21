use runique::prelude::*;

model! {
    ActivationCode,
    table: "activation_codes",
    columns: camelCase,
    pk: id => Pk,
    {
        code: text [required, unique],
        created_at: timestamp [auto_now],
        created_by_id: text [required],
        used_at: timestamp [nullable],
        used_by_guild_id: text [nullable, unique],
        is_active: bool [default: true],

        // ── Accès à durée limitée ───────────────────────────────────────────────────
        // Type d'accès accordé au serveur qui consomme le code.
        // PERMANENT (comportement historique) | TRIAL | SUBSCRIPTION
        access_type: text [default: "PERMANENT"],
        // Durée de l'accès, en minutes. null = accès sans expiration (PERMANENT).
        // La minute est l'unité de stockage unique : elle couvre aussi bien un essai
        // commercial de 15 jours qu'une période de 30 minutes pour tester le flux.
        duration_minutes: int [nullable],
        // Note libre côté admin (nom du client, contexte commercial…).
        label: text [nullable],
    },
}
