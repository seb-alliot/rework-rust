use runique::prelude::*;

// Réglages d'un membre pour le site de son serveur : profil public masqué,
// notifications en MP, séries de visites.
model! {
    SiteMemberSettings,
    table: "site_member_settings",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],

        profile_hidden: bool [default: false],
        // { comments, tickets, shop, voteReminder } : booléens.
        notifications: json [default: "{}"],

        daily_streak: int [default: 0],
        last_daily_key: text [nullable],

        vote_streak: int [default: 0],
        last_vote_day_key: text [nullable],
        last_vote_reminder_at: timestamp_tz [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    meta: {
        unique_together: [(guild_id, user_id)],
    },
}
