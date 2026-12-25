use runique::prelude::*;

// Réglages du module Suggestions, une ligne par serveur, créée à la première
// sauvegarde.
//
// Le salon reste dans la configuration de fonctionnalité (`dashboardFeatureConfigs`),
// que `/suggestion-config` écrit aussi. Pas de champ `enabled` : l'activation
// passe par la page Modules.
model! {
    SuggestionConfig,
    table: "suggestion_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        // Une décision du staff doit porter un commentaire public.
        require_comment: bool [default: true],
        // Les votes restent ouverts sur une suggestion approuvée, jusqu'à sa mise
        // en place ou son refus.
        vote_while_approved: bool [default: false],
        // Rôles autorisés à proposer. Vide = tout le monde.
        allowed_role_ids: array(text) [nullable, default: []],
        // Garde-fous de qui propose. `0` = aucune exigence ; un gestionnaire du
        // serveur passe toujours.
        cooldown_minutes: int [default: 0],
        min_account_age_days: int [default: 0],
        min_member_days: int [default: 0],

        // Prévenir l'auteur en message privé quand le staff tranche.
        notify_author: bool [default: true],
        // Ouvrir un fil de discussion sous chaque nouvelle suggestion.
        create_thread: bool [default: false],
        // Votes « pour » qui signalent la suggestion au staff. `null` = pas de seuil.
        vote_threshold: int [nullable],
        // Épingler le message quand le seuil est atteint ; il est désépinglé à la décision.
        pin_at_threshold: bool [default: false],

        // Récompense de l'auteur quand sa suggestion est acceptée. `0` = rien ; versée
        // seulement si le module concerné (Niveaux, Économie) est actif.
        reward_xp: int [default: 0],
        reward_coins: int [default: 0],
        // Catégories proposées à qui suggère. Vide = pas de catégorie.
        categories: array(text) [nullable, default: []],
        // Le staff voit qui a voté pour et contre sur le dashboard.
        show_voters: bool [default: false],
        // Without it, only admins see the names.
        voters_for_moderators: bool [default: false],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "suggestion_configs_guildId_fkey",
    },
}
