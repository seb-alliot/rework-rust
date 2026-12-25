use runique::prelude::*;

model! {
    RaidProtectionConfig,
    table: "raid_protection_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        // ── Captcha (vérification des nouveaux membres) ────────────────────────────
        captcha_enabled: bool [default: false],
        // Salon de vérification où le code doit être tapé
        captcha_channel_id: text [nullable],
        // Rôle @Non-vérifié appliqué à l'arrivée
        captcha_unverified_role_id: text [nullable],
        // Rôle accordé une fois le captcha réussi
        captcha_verified_role_id: text [nullable],
        // Délai avant expiration (kick)
        captcha_timeout_minutes: int [default: 10],
        // Days the unverified role is reminded (0 = Sunday), at 18:00 guild time.
        captcha_reminder_days: array(i32) [nullable, default: []],
        captcha_reminder_last_date: text [nullable],
        captcha_max_attempts: int [default: 3],
        // KICK | BAN
        captcha_fail_action: text [default: "KICK"],
        captcha_log_channel_id: text [nullable],
        // IMAGE | KEYPAD | VOICE
        captcha_mode: text [default: "IMAGE"],
        // Salon vocal où le bot énonce le code
        captcha_voice_channel_id: text [nullable],
        // Langue d'énonciation. Un code est toujours énoncé entièrement dans une
        // seule langue : mélanger les prononciations le rendrait inintelligible.
        // FR | EN
        captcha_voice_locale: text [default: "FR"],
        // Au-delà de N membres en file d'attente vocale, les arrivants suivants
        // basculent sur le captcha image : la diffusion audio est sérielle, elle ne
        // peut pas absorber un raid.
        captcha_voice_queue_limit: int [default: 25],
        // Quand le captcha s'applique : ALWAYS (chaque arrivée), AUTO (raid ou
        // alerte Shield 3 et plus), SMART (AUTO + comptes au profil suspect).
        captcha_trigger: text [default: "ALWAYS"],
        // L'icône du serveur est incrustée dans l'image du captcha.
        captcha_use_server_icon: bool [default: true],

        // ── Shield (niveau d'alerte du serveur) ────────────────────────────────────
        // 5 = tout va bien … 1 = catastrophe. Change seulement à la main.
        shield_level: int [default: 5],
        shield_panel_channel_id: text [nullable],
        shield_panel_message_id: text [nullable],
        // Salon vocal dont le nom affiche le niveau.
        shield_status_channel_id: text [nullable],
        // Ce que Shield a lui-même activé, pour ne défaire que ça au retour à 5 :
        // { verificationBefore, captchaEnabled, dmLock, raidMode, lockedBits }.
        shield_state: json_binary [nullable],
        shield_changed_at: timestamp [nullable],
        shield_changed_by: text [nullable],

        // ── Anti-raid (détection de vague de joins) ────────────────────────────────
        anti_raid_enabled: bool [default: false],
        // N arrivées…
        anti_raid_join_threshold: int [default: 10],
        // …en T secondes
        anti_raid_join_window_sec: int [default: 60],
        // LOCK (joinlock) | CAPTCHA (captcha forcé) | KICK
        anti_raid_action: text [default: "LOCK"],
        anti_raid_alert_channel_id: text [nullable],
        // Durée du raid mode avant désactivation auto
        anti_raid_auto_disable_minutes: int [default: 30],
        raid_mode_active: bool [default: false],
        raid_mode_activated_at: timestamp [nullable],
        // true = activé à la main (pas d'auto-disable)
        raid_mode_manual: bool [default: false],

        // ── Ancienneté minimale du compte Discord à l'arrivée ──────────────────────
        account_age_guard_enabled: bool [default: false],
        account_age_min_value: int [default: 7],
        // DAYS | MONTHS
        account_age_min_unit: text [default: "DAYS"],
        // ALERT | KICK | BAN
        account_age_action: text [default: "KICK"],
        account_age_alert_channel_id: text [nullable],
        account_age_message: text [default: "Ton compte Discord est trop récent pour rejoindre ce serveur."],
        // Sans exemption, un compte légitime refoulé ne peut plus entrer avant
        // d'avoir atteint l'ancienneté : même un déban manuel est annulé au retour.
        account_age_whitelist: array(text) [nullable, default: []],

        // ── Join Lock (blocage des arrivées) ───────────────────────────────────────
        join_lock_enabled: bool [default: false],
        // null = permanent (renouvelé par cron)
        join_lock_until: timestamp [nullable],
        // Kick les membres qui rejoignent malgré tout
        join_lock_kick: bool [default: true],
        join_lock_message: text [default: "Le serveur est temporairement fermé aux nouvelles arrivées. Merci de réessayer plus tard."],

        // ── DM Lock (blocage des MP entre membres, au-delà des 24h natives) ────────
        dm_lock_enabled: bool [default: false],
        // null = permanent (renouvelé par cron)
        dm_lock_until: timestamp [nullable],

        // ── Reports communautaires (vers un salon staff) ───────────────────────────
        reports_enabled: bool [default: false],
        reports_channel_id: text [nullable],
        // Anti-abus : délai min entre deux reports d'un même membre
        reports_cooldown_sec: int [default: 60],
        // Masquer l'auteur du report dans l'embed staff
        reports_anonymous: bool [default: false],
        // OFF (one incident per report) | TARGET (any open incident of the member) |
        // WINDOW (only if its last report is recent enough)
        reports_grouping: text [default: "TARGET"],
        reports_grouping_window_h: int [default: 24],
        // One thread per incident under the staff message.
        reports_threads: bool [default: true],
        // DM to the reporter once handled: OFF | HANDLED | VERDICT | DETAILED
        reports_notify_reporter: text [default: "VERDICT"],
        // Trusted role: 24 hour preventive timeout and urgent reports.
        reports_trusted_role_id: text [nullable],
        // Role mentioned again on an urgent report.
        reports_mod_role_id: text [nullable],
        // Bad reporters: OFF | FLAG | BLOCK | WARN | TIMEOUT
        reports_abuse_action: text [default: "OFF"],
        reports_abuse_threshold: int [default: 3],
        reports_abuse_window_days: int [default: 30],

        // ── Tag Role (rôle auto pour les membres arborant le tag du serveur) ───────
        tag_role_enabled: bool [default: false],
        tag_role_id: text [nullable],

        // ── Scam filter (liens d'arnaques connus : faux Nitro, phishing…) ──────────
        scam_filter_enabled: bool [default: false],
        // DELETE | DELETE_AND_WARN | DELETE_AND_TIMEOUT | DELETE_AND_BAN
        scam_filter_action: text [default: "DELETE_AND_TIMEOUT"],
        scam_filter_timeout_min: int [default: 60],
        // Domaines supplémentaires bloqués
        scam_filter_custom_domains: array(text) [nullable, default: []],
        // Domaines exemptés
        scam_filter_whitelist: array(text) [nullable, default: []],
        scam_filter_alert_channel_id: text [nullable],
        // Comparaison des images postées avec les hash d'images scam connues
        // (alimentées automatiquement par le honeypot)
        scam_image_filter_enabled: bool [default: false],

        // ── Filtre de codes QR ─────────────────────────────────────────────────────
        // Le phishing par QR de connexion Discord ne contient aucun lien : aucun
        // filtre de domaine ne peut l'attraper. On bloque donc les images porteuses
        // d'un code QR postées par des comptes sans historique sur le serveur.
        scam_qr_filter_enabled: bool [default: false],
        // Au-delà de ce nombre de messages, un membre est considéré comme installé
        // et ses codes QR ne sont plus bloqués (partage légitime : wifi, 2FA, jeu).
        // Le même seuil réserve la lecture OCR aux comptes sans historique.
        scam_qr_trusted_messages: int [default: 50],

        // ── Lecture du texte des images (OCR local) ────────────────────────────────
        // Rattrape les captures photographiées ou recadrées que le hash ne reconnaît
        // pas : le domaine ou le texte lu dans l'image est comparé au jeu de données.
        // Coûteux en CPU, d'où l'activation explicite par serveur.
        scam_ocr_enabled: bool [default: false],

        // ── Invite Guard (contrôle des invitations) ────────────────────────────────
        invite_guard_enabled: bool [default: false],
        // Mode urgence : supprime TOUTES les invitations existantes + toute nouvelle invitation
        invite_emergency_enabled: bool [default: false],
        // Supprime toute invitation non unitaire (maxUses != 1 : les 0/∞ sont refusées)
        invite_require_unitary: bool [default: false],
        // Toute nouvelle invitation doit être validée par le staff (supprimée puis recréée si approuvée)
        invite_validation_enabled: bool [default: false],
        // Anti-spam de création d'invitations : alerte staff au-delà du seuil
        invite_spam_threshold: int [default: 5],
        invite_spam_window_sec: int [default: 60],
        invite_alert_channel_id: text [nullable],
        // Rôles exemptés de toutes les règles d'invitation (le staff configuré l'est d'office)
        invite_bypass_role_ids: array(text) [nullable, default: []],
        // Automatic cap (999, 990 or 950): beyond it, the oldest and least used
        // invites are deleted. Null = off.
        invite_auto_limit: int [nullable],

        // ── Rôles rendus au retour d'un membre ─────────────────────────────────────
        role_persist_enabled: bool [default: false],
        // ALL (sauf les rôles listés) | LIST (seulement les rôles listés)
        role_persist_mode: text [default: "ALL"],
        role_persist_role_ids: array(text) [nullable, default: []],
        role_persist_max_days: int [default: 90],
        // Rend aussi les rôles à permissions (staff, admin) et réinscrit le membre à l'annuaire staff
        role_persist_staff: bool [default: false],

        // ── Automod : autres serveurs ──────────────────────────────────────────────
        // Chaque comportement : OFF | BLACKLIST (serveurs listés refusés) |
        // WHITELIST (seuls les serveurs listés passent).
        other_invites_mode: text [default: "OFF"],
        // Invitations d'ami et de groupe : FOLLOW (suivent la liste) | ALLOW | BLOCK.
        other_friend_invites: text [default: "FOLLOW"],
        // Messages transférés depuis un autre serveur, liens de salon ou d'événement.
        other_forwards_mode: text [default: "OFF"],
        // Tag d'un autre serveur affiché sur le profil : quarantaine tant qu'il reste.
        other_tags_mode: text [default: "OFF"],
        // Serveurs de la liste, « id|nom » (25 au plus). Le nom ne sert qu'à l'affichage.
        other_servers: array(text) [nullable, default: []],
        other_sanction: text [default: "DELETE"],
        other_duration_min: int [nullable, default: 60],

        // ── Automod : extensions de fichiers ───────────────────────────────────────
        // Règle du serveur ; les règles de salon et de catégorie sont dans
        // FileFilterRule et l'emportent (salon, puis catégorie, puis serveur).
        // OFF | BLACKLIST | WHITELIST
        file_filter_mode: text [default: "OFF"],
        // EXECUTABLES | IMAGES | VIDEOS | AUDIO | ARCHIVES | DOCUMENTS
        file_groups: array(text) [nullable, default: []],
        file_extensions: array(text) [nullable, default: []],
        // Fichier déguisé (un .exe renommé .png) supprimé même sans liste blanche.
        file_reject_corrupted: bool [default: false],
        file_sanction: text [default: "DELETE"],
        file_duration_min: int [nullable, default: 60],

        // ── Jail (quarantaine par rôle) ────────────────────────────────────────────
        // Le rôle Jail ne voit aucun salon, sauf celui réservé aux quarantaines s'il
        // existe. Les rôles du membre lui sont retirés et rendus à la levée.
        jail_role_id: text [nullable],
        jail_channel_id: text [nullable],
        jail_strip_roles: bool [default: true],
        // Si l'AutoMod natif de Discord met un profil en quarantaine (pseudo, bio ou
        // tag bloqué), Kotbo synchronise avec sa quarantaine Jail et la lève dès que
        // le membre corrige son profil.
        discord_quarantine_sync_enabled: bool [default: false],
        // Padlock before the nickname of a jailed member, removed on release.
        jail_nickname_lock: bool [default: false],

        // Cleanup after a sanction: BAN | TEMP_BAN | SOFTBAN | KICK | JAIL | TIMEOUT
        sanction_cleanup_types: array(text) [nullable, default: []],
        // Messages of the member over the last 24 hours.
        sanction_cleanup_messages: bool [default: true],
        // Invites created by the member.
        sanction_cleanup_invites: bool [default: true],

        // ── Kotbo Vision (filtre d'images d'arnaque) ───────────────────────────────────
        // Indépendant du filtre de liens : actif par défaut, comme le catalogue
        // global ne bloque que des images déjà confirmées sur plusieurs serveurs.
        vision_enabled: bool [default: true],
        // DELETE | WARN | TIMEOUT | KICK | SOFTBAN | BAN | JAIL
        vision_sanction: text [default: "TIMEOUT"],
        // Durée de la sanction en minutes ; null = permanente (BAN, JAIL).
        vision_duration_min: int [nullable, default: 1440],
        // Salon où sont signalées les correspondances incertaines du catalogue
        // global. Les listes personnalisées ont leur propre salon.
        vision_review_channel_id: text [nullable],
        // Message privé à l'auteur sanctionné.
        vision_notify_member: bool [default: true],
        // Correspondance incertaine : supprimer le message avant la décision du staff.
        vision_uncertain_delete: bool [default: false],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "raid_protection_configs_guildId_fkey",
    },
}
