use runique::prelude::*;

model! {
    TutoringConfig,
    table: "tutoring_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        // Par défaut toutes les 2 semaines
        report_interval_days: int [default: 14],
        // Rappel 2 jours avant
        reminder_days_before: int [default: 2],
        // Temps minimum en test avant validation
        min_test_days: int [default: 14],
        show_vocal_activity: bool [default: true],
        show_absences: bool [default: true],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "tutoring_configs_guildId_fkey",
    },
}
