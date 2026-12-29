use runique::prelude::*;

// Réglages des giveaways d'un serveur : qui peut les lancer, qui peut y jouer.
//
// Sans cette table, seuls « Gérer les messages » côté Discord et les
// administrateurs du dashboard pouvaient créer un concours : aucun moyen de
// confier les giveaways à une équipe animation sans lui donner des droits de
// modération.
model! {
    GiveawayConfig,
    table: "giveaway_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        // Rôles autorisés à créer, clôturer, relancer et supprimer un giveaway,
        // en plus des administrateurs et des porteurs de « Gérer les messages ».
        manager_role_ids: array(text) [nullable, default: []],

        // Rôles exigés pour participer. Vide = ouvert à tout le serveur.
        required_role_ids: array(text) [nullable, default: []],

        // Rôles exclus de la participation, prioritaires sur `requiredRoleIds`.
        blocked_role_ids: array(text) [nullable, default: []],

        // Ancienneté minimale du compte Discord, en jours. 0 = pas de condition.
        min_account_age_days: int [default: 0],

        // Ancienneté minimale sur le serveur, en jours. 0 = pas de condition.
        min_member_age_days: int [default: 0],

        // Niveau minimum exigé, lu dans `MemberLevel`. 0 = pas de condition.
        min_level: int [default: 0],

        // Une personne, une entrée : les comptes liés dans la section Modération ne
        // participent qu'une fois et ne comptent qu'une fois au tirage. Désactivé par
        // défaut, c'est un durcissement que chaque serveur décide.
        block_linked_accounts: bool [default: false],

        // Chances supplémentaires par rôle : `[{ roleId, weight }]`. Le poids le plus
        // élevé parmi les rôles portés s'applique, les rôles ne se cumulent pas.
        bonus_entries: json_binary [default: "[]"],

        // Reprend le bonus de concours accordé au clan vainqueur dans la section
        // Clans. Décocher le refuse pour les giveaways sans toucher aux Clans.
        clan_bonus_enabled: bool [default: true],

        // Chances des membres des clans vainqueurs. 2 reprend le doublement que le
        // tirage appliquait en dur avant que ce bonus soit réglable.
        clan_bonus_weight: int [default: 2],

        // Annonce les rôles avantagés dans l'embed : sans cela, un membre perd sans
        // savoir que d'autres avaient plus de chances que lui.
        show_bonus_roles: bool [default: true],

        // Members the staff excluded, handled from the list of the entrants. Neither the
        // presets nor the reset touch them.
        blocked_user_ids: array(text) [default: []],
        // Shows how many take part on the button.
        show_participant_count: bool [default: false],
        // Adds a button that shows who takes part.
        show_participants_button: bool [default: false],

        // Salon proposé d'office au lancement. `null` n'en propose aucun : un serveur
        // qui publie toujours au même endroit le resélectionnait à chaque concours.
        default_channel_id: text [nullable],

        // Couleurs de l'embed selon l'état du concours.
        embed_color_active: text [default: "#5865F2"],
        embed_color_pending: text [default: "#FAA81A"],
        embed_color_ended: text [default: "#ED4245"],
        embed_color_validated: text [default: "#57F287"],

        // Gabarits de l'embed. `null` vaut le texte d'usine, traduit dans la langue
        // du serveur : les porter en valeur par défaut de colonne les figerait en
        // français pour tout le monde.
        // Variables : {prize}, {winnerCount}, {participants}, {winners}, {host},
        // {id}, {server}, {endsAt}, {endsRelative}.
        title_template: text [nullable],
        description_template: text [nullable],
        footer_template: text [nullable],
        thumbnail_url: text [nullable],
        image_url: text [nullable],

        // Bouton de participation. `joinButtonStyle` vaut PRIMARY, SECONDARY,
        // SUCCESS ou DANGER. Un emoji vide est un choix, pas une absence de réglage.
        join_button_label: text [nullable],
        join_button_emoji: text [nullable],
        join_button_style: text [default: "PRIMARY"],

        // Messages envoyés dans le salon à la clôture.
        announce_winners_template: text [nullable],
        announce_no_winner_template: text [nullable],

        // Réponses éphémères au clic sur le bouton.
        join_reply_template: text [nullable],
        leave_reply_template: text [nullable],

        // Refus de participation. Expliquer comment obtenir le rôle vaut mieux qu'un
        // « non » sec : ces textes sont donc à la main du serveur.
        denied_blocked_template: text [nullable],
        denied_required_template: text [nullable],
        denied_account_age_template: text [nullable],
        denied_member_age_template: text [nullable],
        denied_level_template: text [nullable],
        denied_linked_template: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "giveaway_configs_guildId_fkey",
    },
}
