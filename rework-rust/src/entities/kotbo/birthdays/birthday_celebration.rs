use runique::prelude::*;

// Année où le membre a été fêté, cadeaux compris. Séparée de la date, que le
// membre peut déplacer, effacer puis ressaisir : la fête reste annuelle.
// Ne garde ni le jour ni le mois.
model! {
    BirthdayCelebration,
    table: "birthday_celebrations",
    columns: camelCase,
    pk: (guild_id, user_id, year),
    {
        guild_id: text [required],
        user_id: text [required],
        year: int [required],

        // Annonce publiée, ou réservée par le processus qui la publie. Vide : à
        // publier, ou à reprendre après un échec tant que dure la journée.
        announced_at: timestamp [nullable],
        // Échecs de l'annonce : le staff n'est prévenu qu'au premier.
        announce_attempts: int [default: 0],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "birthday_celebrations_guildId_fkey",
    },
}
