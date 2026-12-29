use runique::prelude::*;

model! {
    MemberProfile,
    table: "member_profiles",
    columns: camelCase,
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

        account_created_at: timestamp [nullable],
        guild_joined_at: timestamp [nullable],
        guild_left_at: timestamp [nullable],
        first_seen_at: timestamp [auto_now],
        last_seen_at: timestamp [auto_now],
        // Fin de l'écran d'accueil Discord (membership screening) : pending → validé
        onboarding_completed_at: timestamp [nullable],

        last_message_at: timestamp [nullable],
        last_message_channel_id: text [nullable],
        message_count: int [default: 0],

        voice_session_count: int [default: 0],
        voice_time_seconds: int [default: 0],
        voice_last_channel_id: text [nullable],
        voice_last_joined_at: timestamp [nullable],
        voice_last_left_at: timestamp [nullable],

        // Ghost Members Analyzer - signaux d'activité silencieuse (lecture, écoute,
        // réactions) qui distinguent un spectateur fidèle d'un compte abandonné.
        last_reaction_at: timestamp [nullable],
        last_dashboard_login_at: timestamp [nullable],
        // Interactions non textuelles cumulées : réactions, boutons, menus, commandes
        interaction_count: int [default: 0],
        // Classification calculée : ACTIVE | SPECTATOR | INACTIVE | NEW
        ghost_status: text [nullable],
        ghost_computed_at: timestamp [nullable],

        roles_snapshot: array(text) [nullable, default: []],

        // Tag de serveur affiche par le membre (user.primaryGuild)
        primary_guild_id: text [nullable],
        primary_guild_tag: text [nullable],
        primary_guild_badge: text [nullable],
        primary_guild_updated_at: timestamp [nullable],

        // Boost en cours (member.premiumSince), historique dans BoostEvent (boosts.prisma)
        boosting_since: timestamp [nullable],

        is_suspected_dc: bool [default: false, column: "isSuspectedDC"],
        // Dernier score de détection calculé (0-100)
        dc_score: int [nullable],
        // Timestamp de la dernière alerte DC envoyée (cooldown 24h)
        last_dc_alert_at: timestamp [nullable],

        moderator_note: text [nullable],

        // Confidentialité : le membre a coupé l'exploitation de sa présence Discord
        // (statut personnalisé, activité en cours, statut en ligne) via
        // `/opt-out presence` ou les réglages de confidentialité du dashboard.
        // Le choix est propre au serveur, comme le reste du profil.
        presence_tracking_opt_out: bool [default: false],
        presence_opt_out_at: timestamp [nullable],

        // Rappel de bump : le membre ne veut plus être mentionné par le rappel qui
        // suit son bump (`/bump-ping desactiver`). Le rappel part quand même, son
        // nom reste affiché sans notification. Propre au serveur, comme le reste.
        bump_reminder_ping_opt_out: bool [default: false],

        // Salons vocaux temporaires : membres pour lesquels ce membre, propriétaire,
        // ne veut plus qu'on lui demande en MP d'appliquer un changement de mode
        // d'écriture à leur exception (`["<userId>", ...]`). `null` = aucun.
        temp_voice_write_no_ask: json_binary [nullable],

        // Réglages enregistrés du membre pour ses salons vocaux temporaires : nom,
        // limite, accès, visibilité, bloqués, autorisés, mode de chat. `null` = rien d'enregistré.
        temp_voice_saved_settings: json_binary [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "member_profiles_guildId_fkey",
    },
    meta: {
        // The search of a member by name leaves the accents aside.
        extensions: ["unaccent"],
        unique_together: [
            (guild_id, user_id) as "member_profiles_guildId_userId_key",
        ],
        indexes: [
            (guild_id, last_seen_at) as "member_profiles_guildId_lastSeenAt_idx",
            (guild_id, guild_joined_at) as "member_profiles_guildId_guildJoinedAt_idx",
            (guild_id, last_message_at) as "member_profiles_guildId_lastMessageAt_idx",
            (guild_id, message_count) as "member_profiles_guildId_messageCount_idx",
            (guild_id, username) as "member_profiles_guildId_username_idx",
            (guild_id, ghost_status) as "member_profiles_guildId_ghostStatus_idx",
            (guild_id, primary_guild_id) as "member_profiles_guildId_primaryGuildId_idx",
            (guild_id, boosting_since) as "member_profiles_guildId_boostingSince_idx",
            (user_id) as "member_profiles_userId_idx",
            (guild_id, guild_left_at) as "member_profiles_guildId_guildLeftAt_idx",
        ],
    },
}
