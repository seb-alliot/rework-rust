use runique::prelude::*;

// Annonce postée, gardée une semaine pour compter les vœux de son bouton.
model! {
    BirthdayAnnouncement,
    table: "birthday_announcements",
    columns: camelCase,
    pk: message_id => Pk,
    {
        guild_id: text [required],
        // Membres fêtés par ce message : ils ne peuvent pas se souhaiter eux-mêmes.
        user_ids: array(text) [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "birthday_announcements_guildId_fkey",
        has_many: BirthdayWish via message_id as wishes,
        has_many: BirthdayGift via message_id as gifts,
    },
    meta: {
        indexes: [
            (created_at) as "birthday_announcements_createdAt_idx",
        ],
    },
}
