use runique::prelude::*;

model! {
    SimulationConfig,
    table: "simulation_configs",
    pk: id => Pk,
    {
        guild_id: text [required, unique],

        enabled: bool [default: false],

        // Salon bac à sable : seul endroit où une simulation peut démarrer.
        test_channel_id: text [nullable],

        // Délai laissé au modérateur pour réagir à un incident avant qu'il expire.
        step_timeout_seconds: int [default: 180],

        // Rôles autorisés à lancer une session pour eux-mêmes (vide = staff configuré)
        trainee_role_ids: json [default: "[]"],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
}
