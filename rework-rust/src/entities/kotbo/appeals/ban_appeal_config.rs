use runique::prelude::*;

model! {
    BanAppealConfig,
    table: "ban_appeal_configs",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        SanctionType as "SanctionType": [
            Warn = "WARN",
            Kick = "KICK",
            Timeout = "TIMEOUT",
            TempBan = "TEMP_BAN",
            Ban = "BAN",
            Softban = "SOFTBAN",
            Jail = "JAIL",
        ],
        VerificationLevel as "VerificationLevel": [
            Link = "LINK",
            Low = "LOW",
            Medium = "MEDIUM",
            High = "HIGH",
        ],
    },
    {
        guild_id: text [required, unique],
        enabled: bool [default: false],

        // Formulaire personnalisé (CustomForm) contenant les questions de l'appel
        form_id: Pk [nullable],

        // Salon staff qui reçoit l'embed avec les boutons de décision
        staff_channel_id: text [nullable],
        // Salon utilisé pour générer l'invitation quand un appel est accepté
        invite_channel_id: text [nullable],

        // Jours à attendre après un refus avant de pouvoir soumettre un nouvel appel
        cooldown_days: int [default: 30],

        // ──────────────────────────────────────────────────────────────────────────
        // Contestation des sanctions (au-delà du seul ban définitif)
        // ──────────────────────────────────────────────────────────────────────────

        // Types de sanction contestables, activés un par un. `[BAN]` reproduit le
        // comportement historique du module (seul un banni pouvait faire appel).
        // Liste de SanctionType : WARN, KICK, TIMEOUT, TEMP_BAN, BAN, SOFTBAN, JAIL.
        appealable_types: array(SanctionType) [nullable, default: ["BAN"]],

        // Nombre maximum de sanctions regroupées dans un même appel.
        max_sanctions_per_appeal: int [default: 3],

        // Une sanction plus vieille que N jours n'est plus contestable (null = sans
        // limite). Évite qu'un membre déterre un warn de 2023.
        appeal_window_days: int [nullable],

        // Cooldown spécifique par type (`{ "WARN": 7 }`), sinon `cooldownDays`.
        cooldown_by_type: json_binary [nullable],

        // Formulaire spécifique par type (`{ "WARN": "<formId>" }`), sinon `formId` :
        // contester un warn ne pose pas les mêmes questions qu'un ban définitif.
        form_id_by_type: json_binary [nullable],

        // Envoie un DM au membre à chaque sanction contestable, avec le bouton
        // « Contester ». Sans cela un membre averti ignore que la page existe.
        notify_on_sanction_dm: bool [default: false, column: "notifyOnSanctionDM"],

        // Le modérateur qui a prononcé la sanction ne peut pas trancher son propre
        // appel (conflit d'intérêt).
        exclude_issuing_moderator: bool [default: true],

        // Le modérateur émetteur est prévenu quand sa sanction est contestée.
        notify_issuing_moderator: bool [default: true],

        appeal_verification: bool [default: false],
        appeal_save_ip: bool [default: true],
        appeal_save_device: bool [default: true],
        appeal_verification_level: choice [enum(VerificationLevel), default: "HIGH"],

        // Envoie automatiquement un DM avec le lien public de l'appel lorsqu'un
        // membre est banni définitivement (pas pour les bannissements temporaires).
        // Configurable depuis le module Appels ET le module Sanctions (même valeur).
        notify_on_ban_dm: bool [default: false, column: "notifyOnBanDM"],

        // Textes personnalisables
        // affiché en haut de la page publique d'appel
        welcome_text: text [nullable],
        // DM envoyé quand l'appel est accepté
        accept_message: text [nullable],
        // DM envoyé quand l'appel est refusé
        deny_message: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: CustomForm via form_id [set_null, cascade] as "ban_appeal_configs_formId_fkey",
        belongs_to: Guild via guild_id [cascade, cascade] as "ban_appeal_configs_guildId_fkey",
    },
}
