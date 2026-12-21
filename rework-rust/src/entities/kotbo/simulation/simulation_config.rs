use runique::prelude::*;

model! {
    SimulationConfig,
    table: "simulation_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        enabled: bool [default: false],

        // Salon bac à sable : seul endroit où une simulation peut démarrer.
        test_channel_id: text [nullable],

        // Délai laissé au modérateur pour réagir à un incident avant qu'il expire.
        step_timeout_seconds: int [default: 180],

        // Rôles autorisés à lancer une session pour eux-mêmes (vide = staff configuré)
        trainee_role_ids: array(text) [nullable, default: []],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "simulation_configs_guildId_fkey",
    },
}
