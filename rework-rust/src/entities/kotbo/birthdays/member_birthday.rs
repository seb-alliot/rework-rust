use runique::prelude::*;

model! {
    MemberBirthday,
    table: "member_birthdays",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],

        day: int [required],
        month: int [required],

        // Dernière année fêtée, recopiée de `BirthdayCelebration` pour que le
        // balayage écarte en base les dates déjà fêtées. La trace fait foi.
        last_celebrated_year: int [nullable],

        // Le membre accepte d'apparaître dans le calendrier du serveur et sur son
        // site. Sans cet accord, sa date n'est montrée qu'à lui et au staff.
        show_in_calendar: bool [default: false],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "member_birthdays_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, user_id) as "member_birthdays_guildId_userId_key",
        ],
        indexes: [
            (month, day) as "member_birthdays_month_day_idx",
        ],
    },
}
