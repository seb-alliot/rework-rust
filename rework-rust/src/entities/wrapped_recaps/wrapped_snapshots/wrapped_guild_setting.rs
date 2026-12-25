use runique::prelude::*;

// Réglages du Wrapped d'un serveur : version publique du Wrapped serveur (activée par un admin) et
// déverrouillage anticipé pour un serveur de test (beta, posé depuis la console admin).
model! {
    WrappedGuildSetting,
    table: "wrapped_guild_settings",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        public_enabled: bool [default: false],
        // null = suit WRAPPED_PUBLIC_FROM ; true = ouvert avant la date ; false = fermé même après.
        lock_override: bool [nullable],
        updated_at: timestamp [auto_now_update],
    },
}
