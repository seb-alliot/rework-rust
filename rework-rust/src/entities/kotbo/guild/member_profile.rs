use runique::prelude::*;

model! {
    MemberProfile,
    table: "member_profiles",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],

        user_tag: text [nullable],
        username: text [nullable],
        global_name: text [nullable],
        display_name: text [nullable],
        avatar_url: text [nullable],
        banner_url: text [nullable],
        accent_color: int [nullable],
        locale: text [nullable],
        is_bot: bool [default: false],
        bio: text [nullable],
        is_profile_private: bool [default: true],

        account_created_at: timestamp_tz [nullable],
        guild_joined_at: timestamp_tz [nullable],
        guild_left_at: timestamp_tz [nullable],
        first_seen_at: timestamp_tz [auto_now],
        last_seen_at: timestamp_tz [auto_now],
        // Fin de l'écran d'accueil Discord (membership screening) : pending → validé
        onboarding_completed_at: timestamp_tz [nullable],

        last_message_at: timestamp_tz [nullable],
        last_message_channel_id: text [nullable],
        message_count: int [default: 0],

        voice_session_count: int [default: 0],
        voice_time_seconds: int [default: 0],
        voice_last_channel_id: text [nullable],
        voice_last_joined_at: timestamp_tz [nullable],
        voice_last_left_at: timestamp_tz [nullable],

        // Ghost Members Analyzer - signaux d'activité silencieuse (lecture, écoute,
        // réactions) qui distinguent un spectateur fidèle d'un compte abandonné.
        last_reaction_at: timestamp_tz [nullable],
        last_dashboard_login_at: timestamp_tz [nullable],
        // Interactions non textuelles cumulées : réactions, boutons, menus, commandes
        interaction_count: int [default: 0],
        // Classification calculée : ACTIVE | SPECTATOR | INACTIVE | NEW
        ghost_status: text [nullable],
        ghost_computed_at: timestamp_tz [nullable],

        roles_snapshot: json [default: "[]"],

        // Tag de serveur affiche par le membre (user.primaryGuild)
        primary_guild_id: text [nullable],
        primary_guild_tag: text [nullable],
        primary_guild_badge: text [nullable],
        primary_guild_updated_at: timestamp_tz [nullable],

        // Boost en cours (member.premiumSince), historique dans BoostEvent (boosts.prisma)
        boosting_since: timestamp_tz [nullable],

        is_suspected_dc: bool [default: false],
        // Dernier score de détection calculé (0-100)
        dc_score: int [nullable],
        // Timestamp de la dernière alerte DC envoyée (cooldown 24h)
        last_dc_alert_at: timestamp_tz [nullable],

        moderator_note: text [nullable],

        // Confidentialité : le membre a coupé l'exploitation de sa présence Discord
        // (statut personnalisé, activité en cours, statut en ligne) via
        // `/opt-out presence` ou les réglages de confidentialité du dashboard.
        // Le choix est propre au serveur, comme le reste du profil.
        presence_tracking_opt_out: bool [default: false],
        presence_opt_out_at: timestamp_tz [nullable],

        // Rappel de bump : le membre ne veut plus être mentionné par le rappel qui
        // suit son bump (`/bump-ping desactiver`). Le rappel part quand même, son
        // nom reste affiché sans notification. Propre au serveur, comme le reste.
        bump_reminder_ping_opt_out: bool [default: false],

        // Salons vocaux temporaires : membres pour lesquels ce membre, propriétaire,
        // ne veut plus qu'on lui demande en MP d'appliquer un changement de mode
        // d'écriture à leur exception (`["<userId>", ...]`). `null` = aucun.
        temp_voice_write_no_ask: json [nullable],

        // Réglages enregistrés du membre pour ses salons vocaux temporaires : nom,
        // limite, accès, visibilité, bloqués, autorisés, mode de chat. `null` = rien d'enregistré.
        temp_voice_saved_settings: json [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        has_many: EventParticipant via profile_id as event_participations,
    },
    meta: {
        unique_together: [(guild_id, user_id)],
        indexes: [
            (guild_id, last_seen_at),
            (guild_id, guild_joined_at),
            (guild_id, last_message_at),
            (guild_id, message_count),
            (guild_id, username),
            (guild_id, ghost_status),
            (guild_id, primary_guild_id),
            (guild_id, boosting_since),
            (user_id),
        ],
    },
}
