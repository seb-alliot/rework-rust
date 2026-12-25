use runique::prelude::*;

model! {
    AutoModConfig,
    table: "automod_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        discord_auto_mod_enabled: bool [default: true],
        spam_enabled: bool [default: false],
        // Max messages in interval
        spam_limit: int [default: 5],
        spam_interval_seconds: int [default: 5],
        // WARN, TIMEOUT
        spam_action: text [default: "TIMEOUT"],
        // Spam à plusieurs dans un même salon : mode lent au lieu des sanctions individuelles
        spam_group_slowmode_enabled: bool [default: false],
        spam_group_slowmode_seconds: int [default: 10],
        spam_group_slowmode_minutes: int [default: 5],
        // Mode lent préventif : s'active avant même qu'un membre dépasse sa limite individuelle
        // quand le débit global du salon s'emballe (N messages de M membres en T secondes).
        preventive_slowmode_enabled: bool [default: false],
        preventive_slowmode_msg_threshold: int [default: 15],
        preventive_slowmode_min_users: int [default: 3],
        preventive_slowmode_window_sec: int [default: 10],
        preventive_slowmode_seconds: int [default: 5],
        preventive_slowmode_minutes: int [default: 5],

        links_enabled: bool [default: false],
        links_action: text [default: "DELETE_AND_WARN"],
        // Whitelisted domains
        links_whitelist: array(text) [nullable, default: []],
        // Un warn par déclenchement d'une règle Discord qui n'est pas gérée par Kotbo
        discord_rules_warn: bool [default: false],
        // 0 = invitations seulement, 1 = liens externes (hors Discord et GIF), 2 = tous les liens
        links_level: int [default: 1],

        // Symboles haineux en Unicode (liste prédéfinie, @kotbo/shared). Les ids
        // listés dans `hateSymbolsAllowed` passent : sens religieux ou culturel.
        hate_symbols_enabled: bool [default: false],
        hate_symbols_action: text [default: "DELETE_AND_WARN"],
        hate_symbols_allowed: array(text) [nullable, default: []],

        caps_enabled: bool [default: false],
        caps_threshold_percent: int [default: 80],
        caps_min_length: int [default: 10],

        emojis_enabled: bool [default: false],
        emojis_limit: int [default: 10],

        mentions_enabled: bool [default: false],
        mentions_limit: int [default: 5],

        ghost_ping_enabled: bool [default: false],
        // ALERT, WARN
        ghost_ping_action: text [default: "ALERT"],

        anti_everyone_enabled: bool [default: false],
        anti_everyone_action: text [default: "DELETE_AND_WARN"],

        // Native Discord AutoMod - Custom Words Filter (Keyword trigger)
        custom_words_enabled: bool [default: false],
        // BLOCK, TIMEOUT, ALERT
        custom_words_action: text [default: "BLOCK"],
        custom_words: array(text) [nullable, default: []],
        custom_words_allow_list: array(text) [nullable, default: []],
        custom_words_timeout_sec: int [default: 60],

        // Native Discord AutoMod - Profanity Filter (KeywordPreset trigger)
        profanity_enabled: bool [default: false],
        profanity_preset_profanity: bool [default: true],
        profanity_preset_sexual: bool [default: true],
        profanity_preset_slurs: bool [default: true],
        // BLOCK, TIMEOUT, ALERT
        profanity_action: text [default: "BLOCK"],
        profanity_allow_list: array(text) [nullable, default: []],
        profanity_timeout_sec: int [default: 60],

        // Native Discord AutoMod - Invite Filter (Keyword trigger for invite links)
        invite_filter_enabled: bool [default: false],
        // BLOCK, TIMEOUT, ALERT
        invite_filter_action: text [default: "BLOCK"],
        invite_filter_allowed_guilds: array(text) [nullable, default: []],
        invite_filter_timeout_sec: int [default: 60],

        anti_bot_enabled: bool [default: false],
        // KICK, BAN
        anti_bot_action: text [default: "KICK"],
        // User IDs autorisés à ajouter des bots
        anti_bot_bypass_users: array(text) [nullable, default: []],
        // Rôles donnés aux bots à leur arrivée, à la place du rôle automatique.
        anti_bot_role_ids: array(text) [nullable, default: []],

        bypass_roles: array(text) [nullable, default: []],
        bypass_channels: array(text) [nullable, default: []],

        // Admin Permission Lock - empêche l'octroi non autorisé de la permission ADMINISTRATOR
        admin_lock_enabled: bool [default: false],
        // voie bot-mediated ; la voie native est toujours auto-revert
        admin_lock_action: text [default: "BLOCK"],
        // rôles "sécurité" habilités à approuver/rejeter, en plus du owner
        admin_lock_security_role_ids: array(text) [nullable, default: []],
        // salon staff/log dédié (fallback: logChannelId)
        admin_lock_notify_channel_id: text [nullable],
        // Staff grades also give their Administrator roles.
        admin_lock_staff_grant_admin: bool [default: false],

        // Admin Permission Lock - sous-fonctionnalité : suspension auto en cas d'activité destructrice en rafale
        burst_suspend_enabled: bool [default: false],
        burst_suspend_fast_limit: int [default: 5],
        burst_suspend_fast_window_sec: int [default: 1],
        burst_suspend_slow_limit: int [default: 10],
        burst_suspend_slow_window_sec: int [default: 60],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "automod_configs_guildId_fkey",
    },
}
