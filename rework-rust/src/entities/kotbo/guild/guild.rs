use runique::prelude::*;

model! {
    Guild,
    table: "guilds",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        DigestFrequency as "DigestFrequency": [
            Daily = "DAILY",
            Weekly = "WEEKLY",
        ],
        SanctionType as "SanctionType": [
            Warn = "WARN",
            Kick = "KICK",
            Timeout = "TIMEOUT",
            TempBan = "TEMP_BAN",
            Ban = "BAN",
            Softban = "SOFTBAN",
            Jail = "JAIL",
        ],
        VerificationMode as "VerificationMode": [
            Dm = "DM",
            Embed = "EMBED",
        ],
        VerificationAction as "VerificationAction": [
            AutoLink = "AUTO_LINK",
            NotifyStaff = "NOTIFY_STAFF",
        ],
        VerificationLevel as "VerificationLevel": [
            Link = "LINK",
            Low = "LOW",
            Medium = "MEDIUM",
            High = "HIGH",
        ],
    },
    {
        propagate_sanctions: bool [default: false],
        // Vue "casier cross-serveur" : partage/consultation de l'historique des sanctions
        // entre serveurs d'une même instance white-label. Réciproque : un serveur désactivé
        // ne partage plus ses sanctions ET ne voit plus celles des autres.
        cross_server_sanctions_enabled: bool [default: true],

        // White-label instance (null = instance principale/default)
        instance_id: Pk [nullable],

        config_channel_id: text [nullable],
        // Writing style wanted by the guild, given to the AIs plugged in over MCP.
        mcp_tone: text [nullable],
        regulation_channel_id: text [nullable],
        regulation_message_id: text [nullable],
        // Le règlement peut dépasser les limites de taille d'un message Discord : il est
        // alors publié en plusieurs messages. `regulationMessageId` reste le premier
        // message (compatibilité dashboard), `regulationMessageIds` liste la suite dans
        // l'ordre de publication.
        regulation_message_ids: array(text) [nullable, default: []],
        regulation_verification_enabled: bool [default: false],
        regulation_role_id: text [nullable],
        regulation_lock_enabled: bool [default: false],
        // Valeurs « Voir le salon » d'avant le masquage, seules à être restaurées.
        regulation_lock_snapshot: json_binary [nullable],
        public_channel_id: text [nullable],
        digest_channel_id: text [nullable],
        meeting_announcement_channel_id: text [nullable],
        meeting_voice_channel_id: text [nullable],
        staff_announcement_channel_id: text [nullable],

        // Salon d'annonce des événements personnalisés
        event_announcement_channel_id: text [nullable],

        moderator_role_id: text [nullable],
        base_staff_role_id: text [nullable],
        test_staff_role_id: text [nullable],
        // Donné à la sortie du staff, retiré au retour
        former_staff_role_id: text [nullable],
        // "On duty" role set by /duty and the duty panel.
        on_duty_role_id: text [nullable],

        recruitment_category_id: text [nullable],
        recruitment_log_channel_id: text [nullable],
        // Automatic rejection rules (null = defaults).
        recruitment_auto_reject: json_binary [nullable],

        digest_enabled: bool [default: false],
        digest_frequency: choice [enum(DigestFrequency), default: "DAILY"],
        // HH:MM
        digest_time: text [default: "08:00"],
        digest_count: int [default: 10],
        digest_role_id: text [nullable],
        digest_custom_text: text [nullable],

        translation_enabled: bool [default: false],
        default_translate_to: text [default: "FR"],

        // Langue des réponses du bot sur ce serveur (override de la locale Discord).
        // null = pas de préférence explicite, on retombe sur interaction.locale/guildLocale.
        language: text [nullable],

        // Identifiant IANA du fuseau du serveur (`Europe/Paris`, `America/Montreal`…).
        // Le process tourne en UTC : sans ce champ, toute date saisie ou affichée par
        // le bot est décalée du fuseau réel du serveur.
        timezone: text [default: "Europe/Paris"],

        global_include_keywords: array(text) [nullable, default: []],
        global_exclude_keywords: array(text) [nullable, default: []],
        global_ignored_keywords: array(text) [nullable, default: []],
        preferences_migrated: bool [default: false],

        code_police_enabled: bool [default: false],

        auto_nickname_moderation_enabled: bool [default: false],
        nickname_moderation_whitelist: array(text) [nullable, default: []],
        nickname_moderation_bypass: array(text) [nullable, default: []],
        nick_mod_on_join: bool [default: true],
        nick_mod_on_update: bool [default: true],
        nick_mod_check_invisible: bool [default: true],
        nick_mod_check_global: bool [default: true],
        nick_mod_check_custom: bool [default: true],
        nick_mod_discord_auto_mod_sync: bool [default: false],

        github_releases_enabled: bool [default: false],
        github_releases_channel_id: text [nullable],
        github_repositories: array(text) [nullable, default: ["facebook/react", "docker/compose", "microsoft/typescript", "vercel/next.js", "sveltejs/svelte"]],

        status_check_channel_id: text [nullable],
        log_channel_id: text [nullable],
        // Salons dont l'activité ne doit générer aucun log avancé (messages, vocal).
        log_ignored_channel_ids: array(text) [nullable, default: []],
        // default | framed | compact
        log_format: text [default: "default"],
        // Channel per log family: { "messages": "<id>" }; missing = log channel.
        log_category_channels: json_binary [default: "{}"],
        // Copies the attachments of a deleted message into its log.
        log_attachment_copy: bool [default: false],
        // Hours messages are remembered for the deletion and edition logs.
        log_message_cache_hours: int [default: 2],

        youtube_enabled: bool [default: false],
        youtube_channel_id: text [nullable],
        nathan_channel_id: text [nullable],
        youtube_short_role_id: text [nullable],
        youtube_video_role_id: text [nullable],

        // Habillage commun des pages publiques du serveur (classements, clans, giveaways...).
        // Thème structuré, validé par `sanitizePublicTheme` ; null = apparence par défaut.
        public_theme: json_binary [nullable],

        // Configuration de la modération du personnel
        warns_to_demote: int [default: 3],
        warns_to_blacklist: int [default: 5],
        blacklist_permanent_by_default: bool [default: false],
        // AUTO, MANUAL
        action_mode: text [default: "MANUAL"],
        demote_remove_all_roles: bool [default: false],

        sanction_sync_enabled: bool [default: false],
        sanction_report_enabled: bool [default: true],
        // Sanctionner un bot (webhook fou, bot compromis) n'a pas de victime a
        // documenter ni de membre a qui rendre des comptes : le rapport n'apporte
        // rien. Desactive par defaut pour ne rien changer aux serveurs en place.
        sanction_report_skip_bots: bool [default: false],
        sanction_alert_channel_id: text [nullable],
        news_channel_id: text [nullable],

        // Salon choisi pour recevoir les broadcasts globaux Kotbo
        broadcast_channel_id: text [nullable],
        // Salon source auquel le serveur a été abonné. S'il n'y est plus abonné, il a
        // retiré l'abonnement sur Discord : la synchro ne le réabonne pas.
        broadcast_followed_source_id: text [nullable],

        activated: bool [default: false],
        activated_at: timestamp [nullable],
        activation_code: text [nullable],
        // Fin du parcours de configuration, et rien d'autre : ni l'offre, ni un
        // acces accorde, ni le statut de la personne connectee ne le remplacent.
        // Tant que cette date est nulle, le dashboard sert le parcours - c'est la
        // seule sortie, et elle appartient au serveur, pas au navigateur ni au
        // visiteur. Ecrite par le paiement (`syncSubscription`) ou par le dernier
        // ecran quand il n'y a rien a payer.
        onboarding_completed_at: timestamp [nullable],
        // Ou l'on en est du parcours, et ce qu'on y a repondu.
        //
        // Le parcours vivait dans le seul `localStorage` : changer d'appareil en
        // cours de route repartait du debut, et le tableau de bord n'avait aucun
        // moyen de proposer « finissez votre configuration ». Le navigateur reste la
        // source rapide - il ecrit a chaque clic, sans aller-retour reseau - et cette
        // colonne recoit la meme chose a chaque etape validee. Au chargement, c'est
        // la version la plus avancee des deux qui gagne.
        //
        // En JSON plutot qu'en colonnes : ce que le parcours retient change a chaque
        // ecran qu'on lui ajoute, et une migration par question rendrait le parcours
        // couteux a faire evoluer. Rien ici ne fait foi cote bot - le serveur Discord
        // reste seul juge de ce qui est reellement pose.
        onboarding_state: json_binary [nullable],
        // true si l'activation provient d'une cascade StaffServerLink (serveur staff lié à un principal activé), pas d'un code direct
        activated_via_staff_link: bool [default: false],

        // ── Accès à durée limitée (essai, abonnement) ──────────────────────────────
        // Nature de l'accès courant : PERMANENT (jamais d'expiration) | TRIAL | SUBSCRIPTION.
        // Pensé pour être piloté par n'importe quelle couche (code d'activation, futur
        // module de paiement) via `accessService`, jamais écrit à la main ailleurs.
        access_type: text [default: "PERMANENT"],
        // Date d'expiration de l'accès. null quand accessType = PERMANENT.
        access_expires_at: timestamp [nullable],
        // Date à laquelle l'accès a effectivement expiré (trace conservée après désactivation).
        access_expired_at: timestamp [nullable],
        // Durée totale de la période en cours, en minutes. Sert à calculer des paliers
        // de rappel proportionnels ; stockée ici pour rester juste même quand l'accès
        // ne vient pas d'un code (geste commercial, futur paiement).
        access_duration_minutes: int [nullable],
        // Paliers de rappel (en minutes restantes) déjà notifiés, pour ne jamais renvoyer deux fois le même.
        access_reminders_sent: array(i32) [nullable, default: []],

        // ── Offre commerciale (facturation Stripe) ─────────────────────────────────
        // Offre courante : FREE | PLUS | PRO | ULTIMATE | CUSTOM. Décide des modules
        // ouverts (`planIncludesModule` dans @kotbo/contracts, appliqué par `moduleGate`).
        // Écrit uniquement par `planService`, jamais à la main depuis une route.
        plan: text [default: "FREE"],
        // Client Stripe rattaché au serveur. Créé au premier paiement et réutilisé
        // ensuite : c'est lui qui porte le moyen de paiement et l'historique de
        // factures affiché dans le portail client.
        stripe_customer_id: text [nullable, unique],
        // Abonnement Stripe en cours. Un serveur n'en a qu'un à la fois : changer
        // d'offre modifie cet abonnement au lieu d'en ouvrir un second.
        stripe_subscription_id: text [nullable, unique],
        // Dernier statut connu, recopié de Stripe : active, trialing, past_due,
        // canceled… Sert à afficher un bandeau d'impayé sans interroger l'API.
        stripe_subscription_status: text [nullable],
        // Prix souscrit, seule donnée qui permet de retrouver l'offre et la
        // périodicité si les variables d'environnement changent de nom.
        stripe_price_id: text [nullable],
        // Résiliation demandée : l'abonnement court jusqu'à la fin de la période
        // payée puis s'arrête. Le serveur garde son offre jusque-là.
        stripe_cancel_at_period_end: bool [default: false],
        // Fin de la période payée en cours, telle que Stripe la déclare. C'est elle
        // qui alimente `accessExpiresAt`, donc les rappels et l'expiration.
        stripe_current_period_end: timestamp [nullable],
        // Utilisateur Discord qui a engagé la dépense : celui qui a lancé le
        // paiement, ou qui a reçu le serveur en cadeau. C'est lui « le payeur » au
        // sens de la page Facturation, qui lui reste ouverte même s'il perd ses
        // droits d'administration Discord - on ne coupe pas quelqu'un de sa propre
        // facture.
        billing_owner_id: text [nullable],
        // Ouvre la page Facturation à tout le staff du serveur (niveau modérateur et
        // au-dessus) et non aux seuls administrateurs. Faux par défaut : un montant
        // débité et une adresse de facturation n'ont pas à circuler dans une équipe
        // de modération sans décision explicite.
        billing_staff_access: bool [default: false],
        // Echeance annuelle pour laquelle l'avis de reconduction a deja ete envoye.
        //
        // L'article L215-1 du code de la consommation impose de prevenir le
        // consommateur entre trois mois et un mois avant le terme d'un abonnement a
        // reconduction tacite. Stocker la date d'echeance visee - et non un simple
        // booleen - rend l'envoi idempotent d'une annee sur l'autre : a la
        // reconduction suivante, `stripeCurrentPeriodEnd` change, et l'avis repart.
        renewal_notice_sent_for: timestamp [nullable],
        // Premier prélèvement refusé de l'impayé en cours : l'offre reste ouverte
        // trois jours à partir de là. Null dès que l'abonnement n'est plus `past_due`.
        payment_failed_at: timestamp [nullable],
        // Échéance de carte déjà signalée au payeur, pour ne prévenir qu'une fois par carte.
        card_expiry_notice_sent_for: timestamp [nullable],

        // Relances en message privé aux administrateurs (adminLifecycleService) :
        // reprendre une configuration laissée en plan, une étape utile restante,
        // ce que Kotbo a fait pendant une longue absence. Chacune part une seule
        // fois par serveur (`lifecycleRemindersSent`), jamais deux à moins d'une
        // semaine d'écart, et le bouton du message les coupe pour le serveur.
        lifecycle_reminders_enabled: bool [default: true],
        lifecycle_reminders_sent: array(text) [nullable, default: []],
        last_lifecycle_reminder_at: timestamp [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],

        clans_enabled: bool [default: false],
        // Héritée : l'unicité de clan est désormais toujours appliquée. La colonne
        // reste pour ne pas casser les bases existantes, mais plus rien ne la lit.
        clans_unique: bool [default: true],
        clan_auto_assign_on_join: bool [default: false],
        // Bilan hebdomadaire publié dans le QG de chaque clan : points de la semaine,
        // meilleurs contributeurs, place au classement. Éteint par défaut, le QG étant
        // un salon de discussion où personne n'a demandé à recevoir un rapport.
        clan_weekly_digest: bool [default: false],
        current_clan_season: int [default: 1],
        clan_season_starts_at: timestamp [nullable],
        clan_season_ends_at: timestamp [nullable],
        clan_xp_from_level_up: bool [default: false],
        clan_xp_per_level_up: int [default: 50],
        // Verse un montant proportionnel à l'XP réellement franchie au lieu du
        // forfait `clanXpPerLevelUp`. Avec une courbe quadratique, le forfait fait
        // rapporter à un vétéran plusieurs fois moins de points par message qu'à un
        // débutant, alors que les deux fournissent le même effort.
        clan_xp_level_up_proportional: bool [default: false],
        // Niveau auquel `clanXpPerLevelUp` reste versé tel quel en mode
        // proportionnel. En dessous le versement est plus faible, au-dessus plus
        // élevé, à proportion de l'XP réellement franchie.
        clan_xp_reference_level: int [default: 25],
        clan_xp_from_boost: bool [default: false],
        clan_xp_per_boost: int [default: 100],
        last_winning_clan_id: text [nullable],
        clan_announcement_channel_id: text [nullable],

        // ── Paris entre membres (onglet Paris de l'espace Clans) ──────────────────
        // Interrupteur propre à l'onglet. Distinct de `clansEnabled` : les paris
        // s'appuient sur les points de clan, mais un serveur peut vouloir des clans
        // sans paris. Éteindre les clans éteint les paris, l'inverse n'est pas vrai.
        bets_enabled: bool [default: false],

        // Salon où les paris sont ouverts, et salon où le récapitulatif est publié
        // une fois le verdict rendu. Sans valeur, le bot retombe sur les salons
        // nommés « faire-des-paris » et « annonce-paris ».
        bet_channel_id: text [nullable],
        bet_announcement_channel_id: text [nullable],

        bet_min_stake: int [default: 10],
        bet_max_stake: int [default: 10000],
        // Paris ouverts simultanément par membre, propositions comprises. Chaque
        // pari accepté gèle des points : sans plafond, un membre immobilise tout son
        // score et sature le salon de défis que personne n'a demandés.
        bet_max_open_per_member: int [default: 5],
        // Au-delà, une proposition jamais acceptée cesse d'être cliquable.
        bet_accept_window_hours: int [default: 48],

        // Formes de paris ouvertes aux membres, en plus du duel qui l'est toujours.
        bet_allow_pool: bool [default: false],
        bet_allow_teams: bool [default: false],
        // Autorise les paris que n'importe qui peut rejoindre, sans adversaire
        // désigné.
        bet_allow_open: bool [default: false],

        // PER_MEMBER | PER_SIDE : mise fixée par personne, ou par camp et divisée
        // entre ses places. `PER_SIDE` impose des camps à effectif fixe, la mise
        // individuelle devant être connue avant que chacun ne paie en entrant.
        bet_stake_mode: text [default: "PER_MEMBER"],

        // Participants et camps par pari. Le premier borne la taille du pot, le
        // second le nombre de boutons tenables dans une annonce.
        bet_max_participants: int [default: 10],
        bet_max_sides: int [default: 4],

        // Récompense le podium des parieurs à la clôture d'une saison.
        //
        // Le palmarès existe toute la saison mais ne débouchait sur rien : sans
        // enjeu à l'arrivée, il n'est qu'un tableau de plus.
        bet_season_reward_enabled: bool [default: false],
        // Rôle donné au meilleur parieur, retiré à ses porteurs précédents à chaque
        // clôture - comme le rôle de chef de clan.
        bet_season_reward_role_id: text [nullable],
        // Prime en points de clan versée sur la **nouvelle** saison : créditée sur
        // l'ancienne, elle serait invisible dans un classement déjà clos. À zéro par
        // défaut, pour qu'activer la récompense ne fausse pas un départ de saison
        // sans qu'on l'ait voulu.
        bet_reward_top1: int [default: 0],
        bet_reward_top2: int [default: 0],
        bet_reward_top3: int [default: 0],

        // Autorise à miser des points qu'on n'a pas encore. Le manque devient une
        // dette (`ClanPointDebt`) prélevée sur les gains futurs.
        bet_allow_debt: bool [default: false],
        // Plafond de dette par membre. Sans lui, un membre mise indéfiniment des
        // points qu'il ne possède pas.
        bet_max_debt: int [default: 5000],
        // Efface les dettes à la clôture d'une saison. Désactivé par défaut : une
        // dette effaçable en attendant la fin de saison revient à offrir la mise à
        // qui parie au bon moment.
        bet_debt_reset_on_season: bool [default: false],

        // Rôles autorisés à trancher un pari, en plus des administrateurs.
        bet_resolver_role_ids: array(text) [nullable, default: []],
        clan_reward_giveaway: bool [default: false],
        clan_reward_xp_boost: bool [default: false],
        clan_reward_xp_boost_rate: float [default: 1.2],
        clan_reward_leader_role: bool [default: false],

        // ── Pont RPG → Clans ───────────────────────────────────────────────────────
        // Même logique que le pont Daily Algo : un interrupteur à part, pour qu'un
        // serveur puisse couper l'apport du RPG au classement des clans sans avoir à
        // remettre à zéro les points de chaque monstre du bestiaire.
        clan_points_from_rpg: bool [default: false],
        // Salon qui relaie chaque gain de points de clan, toutes origines confondues,
        // sans mentionner personne. Vide = aucun relais.
        clan_points_feed_channel_id: text [nullable],

        // ── Drops aléatoires (page Drops) ──────────────────────────────────────────
        // Interrupteur maître de la page. Chaque type de drop garde le sien : couper
        // ici arrête tout sans avoir à éteindre les quatre ressources une par une.
        drops_enabled: bool [default: false],
        // Salon de repli, utilisé par les types de drop qui n'en désignent pas.
        drop_channel_id: text [nullable],
        // Rôle mentionné à l'apparition d'un drop. Vide = aucune mention.
        drop_mention_role_id: text [nullable],
        // Le rôle n'est mentionné que pour les jackpots.
        drop_mention_jackpot_only: bool [default: false],
        // Durée de vie d'un drop que personne ne ramasse, en minutes. Le mode
        // fenêtre a la sienne : elle est annoncée aux membres, celle-ci non.
        // Plancher de cinq minutes appliqué à la lecture (voir `@kotbo/shared`).
        drop_lifetime_minutes: int [default: 60],
        // Délai avant suppression du message d'un drop terminé, en minutes.
        // `0` = jamais : le message reste en place, grisé, comme avant l'option.
        drop_delete_after_minutes: int [default: 0],
        // Drops jackpot : un drop sur `dropJackpotChance` rapporte `dropJackpotMultiplier`
        // fois son montant. Valeurs limitées aux choix proposés (voir `@kotbo/shared`).
        drop_jackpot_enabled: bool [default: false],
        drop_jackpot_chance: int [default: 20],
        drop_jackpot_multiplier: int [default: 5],
        // Règles de ramassage (configuration avancée) : `{ dailyLimit, minMemberDays,
        // requiredRoleId }`. Objet vide = aucune règle, tout le monde ramasse. JSON
        // plutôt qu'une colonne par règle : en ajouter une ne demande pas de migration.
        drop_claim_rules: json_binary [default: "{}"],

        // Rôle Discord du Resp Staff global
        chief_staff_role_id: text [nullable],
        // UserId Discord du Resp Staff actuel
        chief_staff_user_id: text [nullable],

        // Kotbo × AegisAI (toxicité et émotions)

        ticket_category_id: text [nullable],
        ticket_log_channel_id: text [nullable],
        ticket_staff_role_id: text [nullable],
        // Rôles staff de base en plus du précédent, supervision de tous les tickets et
        // rôles mentionnés à l'ouverture. Un type de ticket a les siens dans `ticketTypes`.
        ticket_staff_role_ids: array(text) [nullable, default: []],
        ticket_supervisor_role_ids: array(text) [nullable, default: []],
        ticket_ping_role_ids: array(text) [nullable, default: []],
        ticket_channel_id: text [nullable],
        ticket_embed_title: text [default: "Support Technique"],
        ticket_embed_desc: text [default: "Cliquez sur le bouton ci-dessous pour ouvrir un ticket d'assistance."],
        ticket_embed_button_text: text [default: "Ouvrir un ticket"],
        ticket_embed_color: text [default: "#5865F2"],
        // "BUTTONS" or "DROPDOWN"
        ticket_embed_type: text [default: "BUTTONS"],
        // "CHANNEL", "DM", "THREAD"
        ticket_mode: text [default: "CHANNEL"],
        ticket_dm_relay_channel_id: text [nullable],
        ticket_types: json_binary [nullable],
        ticket_form_enabled: bool [default: true],
        ticket_form_custom_fields: json_binary [nullable],
        ticket_embed_thumbnail: text [nullable],
        ticket_embed_image: text [nullable],
        ticket_embed_footer: text [nullable],
        ticket_embed_author_name: text [nullable],
        ticket_embed_author_icon: text [nullable],
        ticket_welcome_title: text [default: "🎫 Ticket d'Assistance · {type_label}"],
        ticket_welcome_desc: text [default: "Bonjour {user} !\nLe personnel {staff_mention} va prendre en charge votre demande rapidement. En attendant, merci de bien détailler vos questions ou explications.\n\n**Description du problème :**\n{description}"],
        ticket_welcome_color: text [default: "#5865F2"],
        ticket_welcome_thumbnail: text [nullable],
        ticket_welcome_image: text [nullable],
        ticket_welcome_footer: text [default: "Kotbo · Ticket ID: {ticket_id}"],
        ticket_allow_overclaim: bool [default: true],
        // Profils d'equipe pour repondre aux tickets : [{ id, name, avatarUrl }].
        ticket_reply_profiles: json_binary [nullable],
        // "ANY", "SUPERIOR_OR_EQUAL", "NONE"
        ticket_overclaim_permission: text [default: "ANY"],
        // Le premier message d'un staff dans un ticket OPEN vaut prise en charge :
        // evite l'oubli du bouton « Prendre en charge » avant d'intervenir.
        ticket_auto_claim_on_reply: bool [default: false],
        // A new ticket goes to the least loaded staff member, absent ones excluded.
        ticket_auto_assign_enabled: bool [default: false],
        ticket_inactivity_enabled: bool [default: false],
        ticket_inactivity_hours: int [default: 24],
        // Closes the ticket this many hours after the reminder without an answer.
        ticket_inactivity_close_enabled: bool [default: false],
        ticket_inactivity_close_hours: int [default: 24],
        // [{ day, from, to }] in `timezone` (null = no opening hours).
        ticket_support_hours: json_binary [nullable],
        // NOTICE | BLOCK
        ticket_out_of_hours_mode: text [default: "NOTICE"],
        // Empty = default message of the bot.
        ticket_out_of_hours_message: text [default: ""],
        // Summary and draft by AI: the content goes to the model provider.
        ticket_ai_enabled: bool [default: false],
        // Encrypted API key of the guild, never sent back to the dashboard.
        ticket_ai_api_key_enc: text [nullable],
        // Answers a new ticket from the knowledge base; needs the key of the guild.
        ticket_ai_auto_reply_enabled: bool [default: false],
        // Suggests knowledge base articles before a ticket is opened.
        ticket_kb_suggest_enabled: bool [default: false],
        ticket_inactivity_message: text [default: "Bonjour {user}, votre ticket est inactif depuis un moment. N'hésitez pas à y répondre si vous avez toujours besoin d'aide !"],
        // Pendant de l'inactivité côté staff : le membre attend une réponse depuis
        // `ticketStaffReminderMinutes`, le bot relance le staff dans le ticket.
        ticket_staff_reminder_enabled: bool [default: false],
        ticket_staff_reminder_minutes: int [default: 60],
        // Où part la relance : "TICKET" (dans le ticket), "DASHBOARD" (notification
        // du dashboard, MP si la personne l'a activé, résumé du jour compris) ou
        // "CHANNEL" (salon choisi, y compris sur le serveur du staff).
        ticket_staff_reminder_target: text [default: "TICKET"],
        ticket_staff_reminder_channel_id: text [nullable],
        // Blacklist commune aux modules de progression (niveaux, saisons, RPG,
        // économie, quêtes...) : ni gain passif, ni commande, ni bouton. Les salons
        // couvrent aussi leurs fils et les salons d'une catégorie listée.
        progression_blacklist_user_ids: array(text) [nullable, default: []],
        progression_blacklist_role_ids: array(text) [nullable, default: []],
        progression_blacklist_channel_ids: array(text) [nullable, default: []],
        // Question facultative posée après la note du sondage de satisfaction.
        ticket_satisfaction_comment_enabled: bool [default: true],
        ticket_satisfaction_comment_question: text [default: ""],
        // Délai (secondes) avant que le bouton « Ajouter un commentaire » n'expire.
        ticket_satisfaction_comment_timeout: int [default: 120],
        // Salon où republier chaque avis sous forme d'embed. `null` = pas de relais.
        ticket_satisfaction_log_channel_id: text [nullable],
        ticket_satisfaction_log_anonymous: bool [default: false],
        // Salon ouvert mais verrouillé tant qu'aucun staff ne l'a pris en charge :
        // l'auteur et le staff le voient, personne n'y écrit avant le claim.
        ticket_lock_until_claim: bool [default: false],
        // Validation préalable : la demande attend l'accord d'un staff avant que le
        // salon (ou le fil) ne soit créé.
        ticket_approval_enabled: bool [default: false],
        // Salon où atterrissent les demandes à valider. Vide = salon de logs tickets.
        ticket_approval_channel_id: text [nullable],
        // Staff members who must approve a request before it opens (1 to 3).
        ticket_approvals_required: int [default: 1],
        // ── Quotas tickets ────────────────────────────────────────────────────────
        // Chaque quota s'active independamment ; desactive, il n'impose aucune
        // limite. Un type de ticket peut surcharger les valeurs via `ticketTypes`
        // (voir `resolveTicketQuotas`) : `null` sur le type = herite du serveur.

        // Tickets ouverts simultanement par un meme membre (PENDING + OPEN + CLAIMED).
        ticket_quota_open_enabled: bool [default: false],
        ticket_quota_open_max: int [default: 1],
        // Delai minimum entre deux ouvertures, en minutes.
        ticket_quota_cooldown_enabled: bool [default: false],
        ticket_quota_cooldown_minutes: int [default: 30],
        // Nombre d'ouvertures tolerees sur une fenetre glissante.
        ticket_quota_period_enabled: bool [default: false],
        ticket_quota_period_max: int [default: 5],
        ticket_quota_period_hours: int [default: 24],
        // Charge d'un membre du staff : tickets pris en charge et encore ouverts.
        // OFF = pas de plafond, WARN = previent sans empecher, BLOCK = refuse.
        ticket_quota_staff_load_mode: text [default: "OFF"],
        ticket_quota_staff_load_max: int [default: 5],
        // Roles qui passent outre le plafond de charge, meme en mode BLOCK : sans
        // eux, un serveur ou tout le staff est plein ne peut plus prendre un ticket.
        ticket_quota_staff_load_bypass_role_ids: array(text) [nullable, default: []],
        // Reouvertures d'un meme ticket. Remplace la constante MAX_TICKET_RESTORES.
        ticket_quota_reopen_enabled: bool [default: false],
        ticket_quota_reopen_max: int [default: 3],

        // Objectifs de service (SLA) des tickets. Vide = pas d'objectif : la boîte
        // de réception n'affiche alors ni compte à rebours ni dépassement.
        ticket_sla_first_response_minutes: int [nullable],
        ticket_sla_resolution_hours: int [nullable],
        // Warns the managers near the deadline, then once it is passed.
        ticket_sla_alerts_enabled: bool [default: false],
        ticket_sla_escalate_priority: bool [default: true],

        // Avertissement d'enregistrement, montré au membre (lui seul) avant la
        // création de son ticket : conservation, transcription à la fermeture,
        // archivage. Le ticket n'est créé qu'après le délai de lecture.
        ticket_recording_notice_enabled: bool [default: true],
        ticket_recording_notice_seconds: int [default: 10],
        // Texte propre au serveur ; vide = texte par défaut.
        ticket_recording_notice_text: text [nullable],

        // Catégorie où sont rangés les salons des tickets archivés. Vide = le salon
        // reste où il est, seules ses permissions passent en lecture seule.
        ticket_archive_category_id: text [nullable],
        // L'auteur garde-t-il l'accès en lecture à son ticket une fois archivé ?
        ticket_archive_keep_opener_view: bool [default: false],
        // How far the transcript goes: DELETION | CLOSE
        ticket_transcript_end: text [default: "DELETION"],
        // Leaves out what was posted while the ticket was closed.
        ticket_transcript_skip_closed: bool [default: false],
        ticket_transcript_dm_opener: bool [default: true],
        ticket_transcript_dm_staff: bool [default: true],
        // Panneau « Mes anciens tickets » sous l'embed d'ouverture : le membre y
        // retrouve ses tickets clos, leur transcription, et peut demander une
        // réouverture ou la suppression définitive.
        ticket_history_panel_enabled: bool [default: true],
        // Lists the ticket types under the text of the opening panel.
        ticket_panel_show_types: bool [default: true],
        // Le membre peut-il demander lui-même la réouverture d'un de ses tickets ?
        ticket_self_reopen_enabled: bool [default: true],
        // Le membre peut-il supprimer définitivement l'un de ses anciens tickets ?
        ticket_self_delete_enabled: bool [default: false],
        ticket_web_form_enabled: bool [default: false],
        // Lien personnalisé du formulaire : /support/<slug>. L'identifiant du serveur marche toujours.
        ticket_web_slug: text [nullable, unique],
        ticket_inbound_email_enabled: bool [default: false],
        ticket_inbound_email_address: text [nullable],
        ticket_inbound_email_secret: text [nullable],

        auto_thread_enabled: bool [default: false],
        auto_thread_channels: array(text) [nullable, default: []],
        auto_thread_bots_enabled: bool [default: false],

        // Statistics Channels
        stats_enabled: bool [default: false],
        stats_config: json_binary [nullable],

        // ── Collecte analytique (opt-out serveur) ─────────────────────────────────
        // Interrupteur unique du module « analytics ». À false, plus aucune activité
        // de membre n'est enregistrée : messages, vocal, réactions, threads, mots et
        // compteurs d'usage par module s'arrêtent à la source (voir
        // services/analytics/analyticsConsent.ts). Le reste du bot continue de
        // fonctionner : c'est la collecte qui est coupée, pas les fonctionnalités.
        analytics_enabled: bool [default: true],

        // Message logging / global message search
        message_logging_enabled: bool [default: false],
        message_logging_retention_days: int [default: 90],
        message_logging_ignored_channels: array(text) [nullable, default: []],
        message_logging_status: json_binary [nullable],
        // Deleted and edited messages kept 30 minutes in memory for /snipe.
        message_cache_enabled: bool [default: false],

        // Mise en place guidée du serveur : une seule fois par serveur, l'horodatage
        // faisant foi. Un administrateur du bot peut le remettre à null pour rouvrir
        // la création.
        server_template_applied_at: timestamp [nullable],
        server_template_applied_by: text [nullable],
        server_template_sections: array(text) [nullable, default: []],
        // Identifiants créés, par clé du plan. Tous les salons du plan n'ont pas de
        // champ de configuration où se ranger : sans cette trace, une reprise après
        // échec les créerait une seconde fois.
        server_template_refs: json_binary [nullable],

        // Temporary Voice Channels
        temp_voice_enabled: bool [default: false],
        temp_voice_channel_id: text [nullable],
        temp_voice_category_id: text [nullable],
        temp_voice_name_template: text [default: "🔊 Salon de {user}"],
        temp_voice_required_role_id: text [nullable],
        // Politique appliquee aux salons crees par le generateur principal :
        // places, verrouillage, roles autorises d'office, chat texte et pouvoirs du
        // proprietaire. `null` = comportement historique (voir tempVoiceService).
        temp_voice_defaults: json_binary [nullable],
        temp_voice_generators: json_binary [nullable],
        // Demandes d'accès (bouton sur salon verrouillé/réservé) et permissions
        // modérateur, action par action (cf. temp-voice-access.prisma)

        // Honeypot trap channels
        honeypot_enabled: bool [default: false],
        honeypot_channel_id: text [nullable],
        honeypot_sanction: choice [enum(SanctionType), default: "TIMEOUT"],
        honeypot_reinvite: bool [default: false],
        // Délai avant sanction : le membre peut signaler son erreur par un bouton.
        // 0 = sanction immédiate.
        honeypot_grace_seconds: int [default: 0],
        // Durée de la sanction (TIMEOUT, BAN, JAIL) ; null = permanente (BAN, JAIL)
        // ou 28 jours pour un timeout.
        honeypot_duration_min: int [nullable],
        // Message d'avertissement du salon piège : son texte suit la sanction, et
        // il peut afficher le nombre de comptes piégés (compteur incrémenté à chaque
        // sanction).
        honeypot_notice_message_id: text [nullable],
        honeypot_show_count: bool [default: false],
        honeypot_catch_count: int [default: 0],
        // Warning written by the guild (null = default text).
        honeypot_notice_title: text [nullable],
        honeypot_notice_desc: text [nullable],

        // Backup system

        // Fun Channels configuration
        fun_enabled: bool [default: false],
        fun_counting_channel_id: text [nullable],
        fun_one_word_story_channel_id: text [nullable],
        fun_guess_number_channel_id: text [nullable],
        fun_word_chain_channel_id: text [nullable],
        fun_emoji_riddle_channel_id: text [nullable],
        fun_never_say_channel_id: text [nullable],
        fun_emoji_only_channel_id: text [nullable],
        fun_image_of_day_channel_id: text [nullable],
        // Confessions anonymes : salon public, et salon staff où l'auteur est consigné.
        fun_confession_channel_id: text [nullable],
        fun_confession_log_channel_id: text [nullable],
        // Délai minimal entre deux confessions d'un même membre, en secondes (0 = aucun).
        fun_confession_cooldown_seconds: int [default: 60],
        // Comptage et chaîne de mots : une erreur remet le jeu à zéro quand actif ;
        // sinon le message fautif est juste supprimé, sans casser la progression.
        fun_punitive_mode: bool [default: true],
        // Rébus fournis avec Kotbo, tirés avec ceux du staff. Désactivé, seuls les
        // rébus du staff sortent (les nôtres restent le repli si la liste est vide).
        fun_emoji_riddle_use_defaults: bool [default: true],

        // Economy & RPG Module
        economy_enabled: bool [default: false],
        economy_channel_id: text [nullable],

        // Cross-server channel linking

        // Staff server linking

        // Security Verification (anti-DC via dashboard OAuth)
        verification_enabled: bool [default: false],
        verification_mode: choice [enum(VerificationMode), default: "EMBED"],
        verification_action: choice [enum(VerificationAction), default: "NOTIFY_STAFF"],
        verification_channel_id: text [nullable],
        verification_role_id: text [nullable],
        verification_log_channel_id: text [nullable],
        // Salon parent des threads privés créés quand le MP de vérification échoue.
        // Repli sur verificationChannelId, puis sur un ticket si aucun des deux n'est configuré.
        verification_fallback_channel_id: text [nullable],
        verification_embed_title: text [default: "Vérification de sécurité"],
        verification_embed_desc: text [default: "Cliquez sur le bouton ci-dessous pour vérifier votre identité et sécuriser votre compte."],
        verification_embed_color: text [default: "#5865F2"],
        verification_on_join: bool [default: true],
        verification_save_ip: bool [default: true],
        verification_save_device: bool [default: true],
        verification_level_command: choice [enum(VerificationLevel), default: "HIGH"],
        verification_level_join: choice [enum(VerificationLevel), default: "HIGH"],
        // null = désactivé. Nombre de warns déclenchant la vérif auto
        verification_warn_threshold: int [nullable],
        // FULL_AUTO | NOTIFY_STAFF
        verification_warn_auto_mode: text [default: "FULL_AUTO"],
        verification_warn_reason: text [default: "Seuil d'avertissements atteint - vérification de sécurité requise."],

        // Warns pondérés : chaque warn porte un poids (1/2/3) et perd sa valeur avec le temps.
        // Quand actif, les seuils (vérif auto, escalade) utilisent le score pondéré au lieu du compte brut.
        warn_weighting_enabled: bool [default: false],
        // null = pas de décroissance. Un warn ne compte plus après N jours.
        warn_decay_days: int [nullable],
        // Poids des warns posés par l'AutoMod et les filtres ; 0 = rappel, qui ne compte dans aucun seuil.
        automod_warn_weight: int [default: 1],

        // Une sanction archivée est « désactivée mais conservée ». Par défaut elle
        // sort du score de warns et de l'escalade automatique ; ce commutateur permet
        // aux serveurs qui veulent un archivage purement visuel de la garder au bilan.
        count_archived_in_warn_score: bool [default: false],

        // Archivage automatique des warns au-delà de N jours (null = désactivé).
        // Le warn quitte le casier actif sans être effacé, comme un archivage manuel.
        warn_auto_archive_days: int [nullable],

        // Statistiques de mots fréquents (agrégats anonymes par jour, sans contenu brut)
        word_stats_enabled: bool [default: false],
        // Suivi de l'indexation initiale depuis les messages déjà journalisés
        word_stats_backfill_status: json_binary [nullable],
        // Rattrapage des stats de contenu depuis message_logs. La migration qui l'a
        // créé y a posé `cutoff` : le rattrapage ne lit que les messages antérieurs,
        // le tracker live compte tout ce qui suit. Null = rien à rattraper.
        content_stats_backfill_status: json_binary [nullable],
        // Rattrapage des stats de conversation (temps de réponse, interactions), même forme.
        conversation_stats_backfill_status: json_binary [nullable],

        // Hygiène des bans : détection des comptes bannis supprimés par Discord
        ban_hygiene_enabled: bool [default: true],

        // Détection de double compte - intelligence avancée

        // Anniversaires

        // Moteur anti-spam comportemental

        // Sticky bot - message collé en bas de salon

        // Starlight - mise en avant des messages plébiscités

        // Channel Health Monitor

        // Pulse - Server Health Score

        // Rappel de bump - état auto-détecté (Disboard, Discadia, DS.me, Disforge...)

        // Reputation System

        // Ticket Satisfaction

        // Leveling Seasons

        // Ranked (RP compétitif greffé sur le leveling)

        // Staff Performance Evaluations

        // Marketplace

        // Quests

        // Widget (Social Layer SDK)

        // Protection anti-raid (captcha, raid mode, locks, reports, scam filter)

        // Ghost Members Analyzer (audit de présence silencieuse)

        // Interactive Audit Logger (états avant/après + diff visuel)

        // Node Workflow Builder (automatisations par blocs)

        // Staff Simulator (entraînement des modérateurs)
    },
    relations: {
        belongs_to: WhiteLabelInstance via instance_id [set_null, cascade] as "guilds_instanceId_fkey",
        has_many: AdminPermissionRequest via guild_id as admin_permission_requests,
        has_one: AegisConfig via guild_id as aegis_config,
        has_many: AegisDetection via guild_id as aegis_detections,
        has_many: AegisHourlyStat via guild_id as aegis_hourly_stats,
        has_many: AegisMemberDailyStat via guild_id as aegis_member_daily_stats,
        has_many: AegisTopicDailyStat via guild_id as aegis_topic_daily_stats,
        has_many: GuildDailyStat via guild_id as guild_daily_stats,
        has_many: ChannelDailyStat via guild_id as channel_daily_stats,
        has_many: GuildChannelRecord via guild_id as channel_records,
        has_many: GuildWordStat via guild_id as word_stats,
        has_many: MessageContentDailyStat via guild_id as message_content_daily_stats,
        has_many: ContentItemDailyStat via guild_id as content_item_daily_stats,
        has_many: MemberInvite via guild_id as member_invites,
        has_many: GuildInvite via guild_id as guild_invites,
        has_many: SuspendedInviter via guild_id as suspended_inviters,
        has_many: GuildHourlyStat via guild_id as guild_hourly_stats,
        has_many: MemberDailyStat via guild_id as member_daily_stats,
        has_many: ModuleActivationStat via guild_id as module_activation_stats,
        has_many: ModuleUsageStat via guild_id as module_usage_stats,
        has_many: ModulePerformanceStat via guild_id as module_performance_stats,
        has_many: AnalyticsAnnotation via guild_id as analytics_annotations,
        has_many: MemberInteractionDailyStat via guild_id as member_interaction_daily_stats,
        has_many: ChannelResponseDailyStat via guild_id as channel_response_daily_stats,
        has_many: AnalyticsAlertRule via guild_id as analytics_alert_rules,
        has_many: AnalyticsReportSchedule via guild_id as analytics_report_schedules,
        has_many: AnalyticsSavedView via guild_id as analytics_saved_views,
        has_many: CommandUsageDailyStat via guild_id as command_usage_daily_stats,
        has_many: ReactionRoleDailyStat via guild_id as reaction_role_daily_stats,
        has_one: BanAppealConfig via guild_id as ban_appeal_config,
        has_many: BanAppeal via guild_id as ban_appeals,
        has_many: BanAppealSanction via guild_id as ban_appeal_sanctions,
        has_many: BanAppealBlacklist via guild_id as ban_appeal_blacklist,
        has_one: AuditLoggerConfig via guild_id as audit_logger_config,
        has_many: AuditEvent via guild_id as audit_events,
        has_many: AutoThreadConfig via guild_id as auto_thread_configs,
        has_many: ThreadPanel via guild_id as thread_panels,
        has_many: ScheduledTask via guild_id as scheduled_tasks,
        has_many: AutoResponse via guild_id as auto_responses,
        has_many: BannedWord via guild_id as banned_words,
        has_one: AutoModConfig via guild_id as auto_mod_config,
        has_many: ServerBackup via guild_id as backups,
        has_many: ClanBet via guild_id as clan_bets,
        has_many: ClanBetSeasonAward via guild_id as clan_bet_season_awards,
        has_one: BirthdayConfig via guild_id as birthday_config,
        has_many: MemberBirthday via guild_id as member_birthdays,
        has_many: BirthdayAnnouncement via guild_id as birthday_announcements,
        has_many: BirthdayCelebration via guild_id as birthday_celebrations,
        has_many: BumpState via guild_id as bump_states,
        has_many: Campaign via guild_id as campaigns,
        has_one: ChannelHealthConfig via guild_id as channel_health_config,
        has_many: ChannelHealthAlert via guild_id as channel_health_alerts,
        has_many: ChannelHealthArchive via guild_id as channel_health_archives,
        has_many: ChannelLink via source_guild_id as channel_links_as_source,
        has_many: ChannelLink via target_guild_id as channel_links_as_target,
        has_many: ChannelLinkInvite via guild_id as channel_link_invites,
        has_many: ChannelLinkGroup via owner_guild_id as channel_link_groups,
        has_many: ChannelLinkGroupMember via guild_id as channel_link_memberships,
        has_many: Clan via guild_id as clans,
        has_many: ClanWeeklyDigest via guild_id as clan_weekly_digests,
        has_many: ClanMemberContribution via guild_id as clan_member_contributions,
        has_many: ClanContributionEvent via guild_id as clan_contribution_events,
        has_many: ClanDebtSnapshot via guild_id as clan_debt_snapshots,
        has_many: ClanPointDebt via guild_id as clan_point_debts,
        has_one: FunGameState via guild_id as fun_game_state,
        has_many: FunCountingPlayer via guild_id as fun_counting_players,
        has_many: FunEmojiRiddle via guild_id as fun_emoji_riddles,
        has_many: Giveaway via guild_id as giveaways,
        has_one: GiveawayConfig via guild_id as giveaway_config,
        has_many: GiveawayConfigPreset via guild_id as giveaway_config_presets,
        has_many: GiveawayTemplate via guild_id as giveaway_templates,
        has_many: Suggestion via guild_id as suggestions,
        has_one: SuggestionConfig via guild_id as suggestion_config,
        has_many: ReactionRoleMenu via guild_id as reaction_role_menus,
        has_many: Confession via guild_id as confessions,
        has_many: NewsArticle via guild_id as news_articles,
        has_many: NewsCategoryConfig via guild_id as news_category_configs,
        has_many: YoutubeChannelFollow via guild_id as youtube_follows,
        has_many: TwitchChannelFollow via guild_id as twitch_follows,
        has_many: GithubRepoFollow via guild_id as github_follows,
        has_many: HuggingFaceFollow via guild_id as hugging_face_follows,
        has_many: Feed via guild_id as feeds,
        has_many: Convocation via guild_id as convocations,
        has_one: CustomBotConfig via guild_id as custom_bot_config,
        has_one: DashboardSettings via guild_id as dashboard_settings,
        has_many: DashboardAuditLog via guild_id as dashboard_audit_logs,
        has_many: LogSavedView via guild_id as log_saved_views,
        has_many: Notification via guild_id as notifications,
        has_many: DashboardFeatureConfig via guild_id as dashboard_feature_configs,
        has_many: MemberCaseLayout via guild_id as member_case_layouts,
        has_many: DashboardFeatureUserAccess via guild_id as dashboard_feature_user_accesses,
        has_many: DashboardUserSettings via guild_id as dashboard_user_settings,
        has_many: DashboardLayoutPreset via guild_id as layout_presets,
        has_many: DcVoiceSession via guild_id as dc_voice_sessions,
        has_many: DcDetectionSample via guild_id as dc_detection_samples,
        has_many: DcSignalWeight via guild_id as dc_signal_weights,
        has_many: DoingList via guild_id as doing_lists,
        has_many: DropConfig via guild_id as drop_configs,
        has_many: Drop via guild_id as drops,
        has_one: EconomyConfig via guild_id as economy_config,
        has_many: RpgBlackMarketSession via guild_id as rpg_black_market_sessions,
        has_many: RpgProfile via guild_id as rpg_profiles,
        has_many: RpgItem via guild_id as rpg_items,
        has_many: RpgRecipe via guild_id as rpg_recipes,
        has_many: RpgGuild via guild_id as rpg_guilds,
        has_many: RpgAdventureEvent via guild_id as rpg_adventure_events,
        has_many: RpgDrop via guild_id as rpg_drops,
        has_many: RpgMonster via guild_id as rpg_monsters,
        has_many: RpgTitle via guild_id as rpg_titles,
        has_many: RpgQuest via guild_id as rpg_quests,
        has_many: RpgQuestProgress via guild_id as rpg_quest_progress,
        has_many: RpgQuestTeamProgress via guild_id as rpg_quest_team_progress,
        has_many: RpgRaidBoss via guild_id as rpg_raid_bosses,
        has_many: RpgRaid via guild_id as rpg_raids,
        has_many: RpgArenaRecord via guild_id as rpg_arena_records,
        has_many: RpgArenaMatch via guild_id as rpg_arena_matches,
        has_many: RpgCampaignProgress via guild_id as rpg_campaign_progress,
        has_many: RpgBattle via guild_id as rpg_battles,
        has_many: RpgFishCatch via guild_id as rpg_fish_catches,
        has_many: RpgFish via guild_id as rpg_fish,
        has_many: RpgFishBookReward via guild_id as rpg_fish_book_rewards,
        has_many: RpgDungeon via guild_id as rpg_dungeons,
        has_one: ArchipelagoConfig via guild_id as archipelago_config,
        has_many: ArchipelagoSea via guild_id as archipelago_seas,
        has_many: ArchipelagoPurse via guild_id as archipelago_purses,
        has_many: Event via guild_id as events,
        has_many: CustomForm via guild_id as custom_forms,
        has_many: CustomFormSubmission via guild_id as custom_form_submissions,
        has_one: GhostAnalyzerConfig via guild_id as ghost_analyzer_config,
        has_many: GhostPruneRun via guild_id as ghost_prune_runs,
        has_many: GuildRegulationArticle via guild_id as regulation_articles,
        has_many: MemberProfile via guild_id as member_profiles,
        has_one: WelcomeConfig via guild_id as welcome_config,
        has_many: WelcomeMessage via guild_id as welcome_messages,
        has_one: WelcomeThreadConfig via guild_id as welcome_thread_config,
        has_many: GuildLogEventConfig via guild_id as log_event_configs,
        has_many: TempVoiceChannel via guild_id as temp_voice_channels,
        has_many: LevelingSeason via guild_id as leveling_seasons,
        has_many: SeasonSnapshot via guild_id as season_snapshots,
        has_many: MemberLevel via guild_id as member_levels,
        has_many: LevelRoleReward via guild_id as level_role_rewards,
        has_one: LevelConfig via guild_id as level_config,
        has_many: ActivityRole via guild_id as activity_roles,
        has_many: XpBoost via guild_id as xp_boosts,
        has_many: AutoLeaderboard via guild_id as auto_leaderboards,
        has_many: Lottery via guild_id as lotteries,
        has_many: MarketplaceListing via guild_id as marketplace_listings,
        has_many: MarketplaceTransaction via guild_id as marketplace_transactions,
        has_many: McpApiKey via guild_id as mcp_api_keys,
        has_many: MemberProfileHistory via guild_id as member_profile_histories,
        has_many: MessageLog via guild_id as message_logs,
        has_many: CodePoliceRule via guild_id as code_police_rules,
        has_many: LinkedAccount via guild_id as linked_accounts,
        has_many: LinkedAccountPrimary via guild_id as linked_account_primaries,
        has_many: Sanction via guild_id as sanctions,
        has_many: BanHygieneRecord via guild_id as ban_hygiene_records,
        has_many: SanctionTable via guild_id as sanction_tables,
        has_many: SanctionEvidenceFile via guild_id as sanction_evidence_files,
        has_many: SanctionDeletion via guild_id as sanction_deletions,
        has_many: SanctionReport via guild_id as sanction_reports,
        has_many: OutgoingWebhook via guild_id as outgoing_webhooks,
        has_many: StaffTask via guild_id as staff_tasks,
        has_many: StaffCall via guild_id as staff_calls,
        has_many: DatePoll via guild_id as date_polls,
        has_many: StaffAvailability via guild_id as staff_availabilities,
        has_one: CallPermissionConfig via guild_id as call_permission_config,
        has_many: StaffReminder via guild_id as reminders,
        has_many: PulseSnapshot via guild_id as pulse_snapshots,
        has_many: QuestDefinition via guild_id as quest_definitions,
        has_many: QuestProgress via guild_id as quest_progress,
        has_one: RaidProtectionConfig via guild_id as raid_protection_config,
        has_many: FileFilterRule via guild_id as file_filter_rules,
        has_many: MemberJail via guild_id as member_jails,
        has_many: VisionList via guild_id as vision_lists,
        has_many: VisionReview via guild_id as vision_reviews,
        has_many: VisionBlock via guild_id as vision_blocks,
        has_many: MemberRoleSnapshot via guild_id as member_role_snapshots,
        has_many: CaptchaSession via guild_id as captcha_sessions,
        has_many: ScamImageHash via guild_id as scam_image_hashes,
        has_many: ScamDomain via guild_id as scam_domains,
        has_many: ScamTextSample via guild_id as scam_text_samples,
        has_many: InviteApprovalRequest via guild_id as invite_approval_requests,
        has_many: MemberReport via guild_id as member_reports,
        has_many: ReportIncident via guild_id as report_incidents,
        has_many: ReportReporterFlag via guild_id as report_reporter_flags,
        has_one: ModTransparencyConfig via guild_id as mod_transparency_config,
        has_many: ChannelLockdown via guild_id as channel_lockdowns,
        has_one: RankedConfig via guild_id as ranked_config,
        has_many: RankedMember via guild_id as ranked_members,
        has_many: RankedTierRole via guild_id as ranked_tier_roles,
        has_many: RankedRpLog via guild_id as ranked_rp_logs,
        has_many: RankedEvent via guild_id as ranked_events,
        has_many: RankedSeasonEntry via guild_id as ranked_season_entries,
        has_many: RecruitmentCandidature via guild_id as candidatures,
        has_many: RecruitmentForm via guild_id as recruitment_forms,
        has_many: RecruitmentPanel via guild_id as recruitment_panels,
        has_many: ReputationVote via guild_id as reputation_votes,
        has_one: ReputationConfig via guild_id as reputation_config,
        has_many: SecurityVerification via guild_id as security_verifications,
        has_one: SimulationConfig via guild_id as simulation_config,
        has_many: SimulationScenario via guild_id as simulation_scenarios,
        has_many: SimulationSession via guild_id as simulation_sessions,
        has_one: CommunitySite via guild_id as community_site,
        has_one: SpamDetectionConfig via guild_id as spam_detection_config,
        has_many: SpamDetectionSample via guild_id as spam_detection_samples,
        has_many: SpamSignalWeight via guild_id as spam_signal_weights,
        has_many: StaffEvaluation via guild_id as staff_evaluations,
        has_many: StaffResignation via guild_id as staff_resignations,
        has_many: StaffServerLink via main_guild_id as staff_server_links_as_main,
        has_many: StaffServerLink via staff_guild_id as staff_server_links_as_staff,
        has_many: StaffAbsence via guild_id as staff_absences,
        has_many: StaffMeeting via guild_id as staff_meetings,
        has_many: StaffManagerNote via guild_id as staff_manager_notes,
        has_many: StaffPoll via guild_id as staff_polls,
        has_many: StaffProcedure via guild_id as staff_procedures,
        has_many: StaffMember via guild_id as staff_members,
        has_many: StaffClearanceLevel via guild_id as staff_clearance_levels,
        has_many: StaffRole via guild_id as staff_roles,
        has_many: StaffListPanel via guild_id as staff_list_panels,
        has_one: StaffOrgCanvas via guild_id as staff_org_canvas,
        has_many: StaffHierarchy via guild_id as staff_hierarchies,
        has_one: StarboardConfig via guild_id as starboard_config,
        has_many: StickyMessage via guild_id as sticky_messages,
        has_one: TempVoiceAccessRequestConfig via guild_id as temp_voice_access_request_config,
        has_one: TempVoiceModPermissionsConfig via guild_id as temp_voice_mod_permissions_config,
        has_many: TicketSatisfaction via guild_id as ticket_satisfactions,
        has_many: Ticket via guild_id as tickets,
        has_many: TicketBlacklist via guild_id as ticket_blacklist,
        has_many: TicketMacro via guild_id as ticket_macros,
        has_many: TicketKbArticle via guild_id as ticket_kb_articles,
        has_one: TicketTranscriptStorage via guild_id as ticket_transcript_storage,
        has_one: TicketGithubIntegration via guild_id as ticket_github_integration,
        has_many: TicketStaffSignature via guild_id as ticket_staff_signatures,
        has_many: Tournament via guild_id as tournaments,
        has_one: RpgTowerConfig via guild_id as rpg_tower_config,
        has_many: RpgTowerReward via guild_id as rpg_tower_rewards,
        has_many: RpgTowerProfile via guild_id as rpg_tower_profiles,
        has_one: RpgClanTowerConfig via guild_id as rpg_clan_tower_config,
        has_many: RpgClanTowerEvent via guild_id as rpg_clan_tower_events,
        has_one: TutoringConfig via guild_id as tutoring_config,
        has_many: TutoringItem via guild_id as tutoring_items,
        has_many: WelcomeExperiment via guild_id as welcome_experiments,
        has_one: WellbeingConfig via guild_id as wellbeing_config,
        has_many: WellbeingCase via guild_id as wellbeing_cases,
        has_many: WellbeingProfile via guild_id as wellbeing_profiles,
        has_many: WellbeingDistressSignal via guild_id as wellbeing_distress_signals,
        has_many: WellbeingBreakGlassLog via guild_id as wellbeing_break_glass_logs,
        has_many: GuildNetworkMember via guild_id as network_memberships,
        has_many: WidgetSubscription via guild_id as widget_subscriptions,
        has_many: Workflow via guild_id as workflows,
        has_many: WorkflowExecution via guild_id as workflow_executions,
        has_many: WorkflowTemporaryRole via guild_id as workflow_temporary_roles,
        has_many: WorkflowVariable via guild_id as workflow_variables,
        has_many: WrappedSlideReaction via guild_id as wrapped_slide_reactions,
        has_one: WrappedAnnouncement via guild_id as wrapped_announcement,
        has_many: MemberHourlyStat via guild_id as member_hourly_stats,
        has_many: MemberGainDailyStat via guild_id as member_gain_daily_stats,
        has_many: WrappedBaseline via guild_id as wrapped_baselines,
        has_many: VoiceCoPresenceDailyStat via guild_id as voice_co_presence_daily_stats,
        has_many: MessageReactionDailyStat via guild_id as message_reaction_daily_stats,
        has_many: ShieldRaidLog via guild_id as shield_raid_logs,
        has_many: MemberRoleGain via guild_id as member_role_gains,
        has_many: StaffGradeChange via guild_id as staff_grade_changes,
    },
}
