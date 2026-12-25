use runique::prelude::*;

model! {
    BirthdayConfig,
    table: "birthday_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        // Salon où le bot souhaite les anniversaires. Sans salon, pas d'annonce.
        channel_id: text [nullable],
        // Rôle porté pendant 24 heures le jour de l'anniversaire. Sans rôle, aucun.
        role_id: text [nullable],
        // Message d'annonce, avec les placeholders habituels ({user}, {serveur}...).
        // Vide : le message par défaut, dans la langue du serveur.
        message: text [nullable],
        // Variantes tirées au sort avec `message`.
        extra_messages: array(text) [nullable, default: []],
        // Message quand plusieurs membres sont fêtés le même jour, avec {users}.
        group_message: text [nullable],
        // Heure locale du serveur (0 à 23) à laquelle part l'annonce.
        announce_hour: int [default: 0],
        embed_enabled: bool [default: false],
        embed_color: text [nullable],
        image_url: text [nullable],
        // Bouton « Souhaiter un bon anniversaire » sous l'annonce.
        wish_button: bool [default: true],
        // Message privé au membre le jour J. Vide : le message par défaut.
        dm_enabled: bool [default: false],
        dm_message: text [nullable],

        // Salon du staff prévenu la veille, et dernier jour prévenu (AAAA-MM-JJ,
        // heure locale) pour ne prévenir qu'une fois.
        reminder_channel_id: text [nullable],
        last_reminder_on: text [nullable],

        // Calendrier du mois en image, limité aux membres qui l'ont accepté.
        // `calendarKey` (AAAA-MM-JJ) dit quel jour l'image a été dessinée : elle est
        // redessinée chaque jour, et dès qu'une date ou un accord change (clé vidée).
        calendar_channel_id: text [nullable],
        calendar_message_id: text [nullable],
        calendar_key: text [nullable],

        // Cadeau versé le jour de l'anniversaire, si l'économie ou le leveling tournent.
        gift_coins: int [default: 0],
        gift_xp: int [default: 0],
        // Personal XP boost for 24 hours on the day; 0 = none.
        gift_xp_boost: float [default: 0],
        // Rôle gardé et objet de boutique offerts par le serveur le jour J.
        gift_role_id: text [nullable],
        gift_item_id: text [nullable],
        // Bouton « Offrir un cadeau » sous l'annonce : un membre donne de ses pièces.
        member_gifts: bool [default: false],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "birthday_configs_guildId_fkey",
    },
}
