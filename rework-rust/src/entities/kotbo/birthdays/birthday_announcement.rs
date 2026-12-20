use runique::prelude::*;

// Annonce postée, gardée une semaine pour compter les vœux de son bouton.
model! {
    BirthdayAnnouncement,
    table: "birthday_announcements",
    pk: message_id => Pk,
    {
        guild_id: text [required],
        // Membres fêtés par ce message : ils ne peuvent pas se souhaiter eux-mêmes.
        user_ids: json [default: "[]"],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        has_many: BirthdayWish via message_id as wishes,
        has_many: BirthdayGift via message_id as gifts,
    },
    meta: {
        indexes: [(created_at)],
    },
}
