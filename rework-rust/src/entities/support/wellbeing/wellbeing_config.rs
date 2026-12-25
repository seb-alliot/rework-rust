use runique::prelude::*;

model! {
    WellbeingConfig,
    table: "wellbeing_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        enabled: bool [default: false],
        team_role_ids: array(text) [nullable, default: []],
        team_user_ids: array(text) [nullable, default: []],
        director_role_ids: array(text) [nullable, default: []],
        director_user_ids: array(text) [nullable, default: []],
        require_reason: bool [default: true],
        // Alertes : salon et membres prévenus, et événements qui les déclenchent
        // (BREAK_GLASS | EMERGENCY_READ | TEAM_READ | CASE_CHANGE | CONFIG_CHANGE | REPORT | REMINDER | MEMBERSHIP_CHANGE | PURGE_SOON | UNUSUAL_ACCESS | DISSOLUTION | DISTRESS | SANCTION_SIGNAL).
        alert_channel_id: text [nullable],
        alert_user_ids: array(text) [nullable, default: []],
        alert_events: array(text) [nullable, default: ["BREAK_GLASS", "EMERGENCY_READ", "CONFIG_CHANGE", "REPORT", "REMINDER", "MEMBERSHIP_CHANGE", "PURGE_SOON", "UNUSUAL_ACCESS", "DISSOLUTION", "DISTRESS"]],
        // Accès d'urgence validé par une seconde personne (direction ou cellule).
        break_glass_approval: bool [default: false],
        // Signalements depuis Discord (/confidentiel signaler).
        report_enabled: bool [default: false],
        // Relance d'un dossier critique resté sans activité pendant ce nombre de jours.
        stale_critical_days: int [default: 7],
        // Ressources d'aide : [{ label, url?, phone?, description? }].
        resources: json_binary [default: "[]"],
        // Revue périodique des accès : dernière confirmation du propriétaire, dernier rappel envoyé.
        access_reviewed_at: timestamp [nullable],
        access_review_sent_at: timestamp [nullable],
        // Suppléant : reçoit les relances des dossiers dont le référent est absent.
        backup_user_id: text [nullable],
        // Dernier résumé hebdomadaire envoyé aux membres de la cellule.
        digest_sent_at: timestamp [nullable],
        // Désactivation demandée par le propriétaire : appliquée 24 h plus tard, annulable d'ici là.
        // `dissolutionKind` : CONFIG (cellule désactivée) ou MODULE (module éteint).
        dissolution_at: timestamp [nullable],
        dissolution_by_id: text [nullable],
        dissolution_by_name: text [nullable],
        dissolution_kind: text [nullable],
        // Protocole de crise : étapes ajoutées au plan d'action d'un dossier qui devient critique.
        crisis_protocol: bool [default: true],
        // Rappel « prendre des nouvelles » d'un dossier résolu, ce nombre de jours après (0 : jamais).
        follow_up_days: int [default: 30],
        // Prévenir le modérateur et le référent quand une personne suivie est sanctionnée.
        sanction_signal: bool [default: false],
        // Repérer les mots de détresse dans les messages du serveur.
        distress_watch: bool [default: false],
        // Référents partagés avec les autres cellules du réseau de serveurs qui
        // partagent aussi : un dossier peut être confié à l'un de leurs membres.
        network_pool: bool [default: false],
        // Durée de vie d'une note de fiche, en mois (1 à 36) ; 3 mois après le départ du serveur.
        profile_retention_months: int [default: 12],
        // Étapes ajoutées par la cellule à la vue en colonnes : [{ id, label }].
        board_columns: json_binary [default: "[]"],
        // Réglages de la cellule : catégories et trames [{ id, label, template }],
        // étapes du protocole de crise [{ label, dueHours }], plans d'action types
        // [{ id, label, tasks: [{ label, dueDays }] }] et étiquettes [{ id, label }] ;
        // une catégorie peut porter le plan appliqué à sa création (planId).
        case_categories: json_binary [default: "[]"],
        crisis_tasks: json_binary [default: "[]"],
        task_plans: json_binary [default: "[]"],
        case_tags: json_binary [default: "[]"],
        // Trames de notes de fiche [{ id, label, text }].
        note_templates: json_binary [default: "[]"],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "wellbeing_configs_guildId_fkey",
    },
}
