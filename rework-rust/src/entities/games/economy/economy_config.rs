use runique::prelude::*;

model! {
    EconomyConfig,
    table: "economy_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        enabled: bool [default: false],
        rpg_enabled: bool [default: false],
        guilds_enabled: bool [default: false],
        shop_enabled: bool [default: false],

        currency_name: text [default: "KotboCoins"],
        currency_emoji: text [default: "🪙"],
        currency_icon: text [nullable],
        daily_reward_min: int [default: 50],
        daily_reward_max: int [default: 150],
        // Heures de recharge du /daily
        daily_cooldown_hour: int [default: 20],

        // Salaire de /travailler : tirage entre min et max, plus un bonus par niveau RPG.
        // L'XP est fixe, sans tirage.
        work_reward_min: int [default: 50],
        work_reward_max: int [default: 99],
        work_level_bonus: int [default: 10],
        work_cooldown_min: int [default: 60],
        work_xp_reward: int [default: 15],

        // Temps entre chaque aventure (en minutes)
        adventure_cooldown_min: int [default: 30],
        max_energy: int [default: 100],
        energy_recovery_per_hour: int [default: 10],

        // Délais entre deux combats. Le boss a le sien, distinct de son `bossRespawnHours` :
        // celui-ci empêche de refaire le même boss, `bossCooldownMin` d'enchaîner deux boss
        // différents. 0 = enchaînement libre.
        fight_cooldown_sec: int [default: 120],
        boss_cooldown_min: int [default: 2],

        // Surcoût de la traque d'une créature choisie, en pourcentage du combat ordinaire :
        // énergie dépensée et délai avant le combat suivant.
        hunt_energy_percent: int [default: 150],
        hunt_cooldown_percent: int [default: 200],

        // Arena: open or not, entry level, energy per duel, wait between two duels.
        arena_enabled: bool [default: true],
        arena_min_level: int [default: 5],
        arena_energy_cost: int [default: 20],
        arena_cooldown_min: int [default: 5],

        // Prices: change class, reset the skill tree, remove an enchantment.
        reclass_cost: int [default: 2500],
        respec_cost: int [default: 1500],
        disenchant_cost: int [default: 750],

        // Level of the class choice, stat points per level gained.
        class_unlock_level: int [default: 5],
        stat_points_per_level: int [default: 3],

        // Daily streak (in %) and bonus of the first win of the day.
        daily_streak_early_step_pct: int [default: 10],
        daily_streak_early_days: int [default: 5],
        daily_streak_late_step_pct: int [default: 1],
        daily_streak_max_bonus_pct: int [default: 100],
        first_win_bonus_pct: int [default: 50],

        // Dungeons: idle time that loses a run, dungeons per guild.
        dungeon_idle_timeout_min: int [default: 60],
        dungeons_per_guild_max: int [default: 20],

        // Raids: share split equally, the rest follows the damage dealt.
        raid_equal_share_pct: int [default: 30],

        // Fishing: draw weight of each rarity (0 = never drawn).
        fish_weight_common: int [default: 60],
        fish_weight_uncommon: int [default: 25],
        fish_weight_rare: int [default: 10],
        fish_weight_epic: int [default: 4],
        fish_weight_legendary: int [default: 1],

        // Campaign: open or not, rewards and goals in % of the catalogue.
        campaign_enabled: bool [default: true],
        campaign_reward_pct: int [default: 100],
        campaign_target_pct: int [default: 100],

        // Guild village: open or not, cost of the tiers in % of the catalogue, caps
        // of the cumulated perks in %.
        village_enabled: bool [default: true],
        guild_building_cost_pct: int [default: 100],
        guild_shop_discount_cap_pct: int [default: 30],
        guild_forge_success_cap_pct: int [default: 15],
        guild_xp_bonus_cap_pct: int [default: 50],
        guild_coin_bonus_cap_pct: int [default: 50],

        // Annonce du premier joueur à vaincre une créature : NONE, BOSSES (boss seulement,
        // pour ne pas inonder le salon des dizaines de monstres ordinaires) ou ALL.
        first_kill_announce: text [default: "NONE"],
        first_kill_channel_id: text [nullable],

        // Garde-fous anti-abus (gambling / transferts)
        // Mise maximale autorisée pour dice/roulette/rps
        max_bet_amount: int [default: 1000],
        // Nombre maximal de parties de jeux d'argent par jour et par membre
        max_daily_bets: int [default: 20],
        // Montant maximal transférable en une fois via /rpg-pay
        max_transfer_amount: int [default: 5000],
        // Temps minimum entre deux transferts (en minutes)
        transfer_cooldown_min: int [default: 15],

        // Taxe de l'hôtel des ventes : part du prix de vente retenue sur ce que touche le vendeur.
        // Les pièces retenues disparaissent, ce qui freine l'inflation de la monnaie.
        marketplace_tax_percent: int [default: 5],
        // The market between players. Bounds: `economy/marketplace.ts` of @kotbo/shared.
        market_max_duration_hours: int [default: 168],
        // Open listings of a member, 0 = no limit.
        market_max_listings: int [default: 0],
        market_min_unit_price: int [default: 1],
        market_max_unit_price: int [default: 100000000],
        market_blocked_item_ids: array(text) [nullable, default: []],
        // An auction with a bid can't be taken back.
        market_lock_bid_auctions: bool [default: true],
        market_bid_step_percent: int [default: 5],
        market_anti_snipe_min: int [default: 5],
        market_dm_enabled: bool [default: true],
        market_announce_channel_id: text [nullable],
        market_announce_listings: bool [default: true],
        // 0 = big sales are never announced.
        market_big_sale_price: int [default: 0],

        // ── Marché noir ─────────────────────────────────────────────────────────
        // Une fenêtre d'ouverture courte, à heure imprévisible, où chaque membre se voit
        // proposer sa propre sélection d'objets de la boutique à prix cassé.
        black_market_enabled: bool [default: false],
        // Périodicité moyenne entre deux ouvertures
        black_market_interval_days: int [default: 7],
        // Durée de la fenêtre d'ouverture, en minutes
        black_market_duration_min: int [default: 120],
        // Nombre d'offres tirées par membre
        black_market_offer_count: int [default: 4],
        // Achats maximum par offre
        black_market_max_quantity: int [default: 3],
        // Remise minimale appliquée, en pourcentage
        black_market_discount_min: int [default: 20],
        // Remise maximale appliquée, en pourcentage
        black_market_discount_max: int [default: 50],
        // Annonce : NONE = découverte passive via le hub /rpg, CHANNEL = message public,
        // CHANNEL_ROLE = message public avec mention du rôle `blackMarketRoleId`.
        black_market_announce: text [default: "NONE"],
        black_market_channel_id: text [nullable],
        black_market_role_id: text [nullable],

        // ── Difficulté du bestiaire ─────────────────────────────────────────────
        // Dernier préréglage appliqué aux créatures du serveur (EASY, NORMAL, HARD).
        // Il ne modifie rien au jeu : les statistiques sont réécrites sur les fiches au
        // moment du clic. La valeur n'est gardée que pour savoir de quel palier partir
        // au préréglage suivant, sans quoi deux clics se multiplieraient entre eux.
        // Les boss et les monstres ordinaires se règlent séparément.
        // Les prix de la boutique ont leur propre palier, appliqué aux seuls objets créés par
        // le serveur : le catalogue livré n'a pas de copie locale, un objet étant désigné par son
        // identifiant dans les inventaires, les recettes et les offres du marché noir.
        boss_difficulty: text [default: "NORMAL"],
        monster_difficulty: text [default: "NORMAL"],
        shop_difficulty: text [default: "NORMAL"],

        // ── Raid hebdomadaire ───────────────────────────────────────────────────
        // Chaque équipe affronte sa propre instance du boss, dont la réserve de points de
        // vie suit son effectif : une instance partagée par tout le serveur laisserait les
        // petites équipes sans rien à frapper.
        raid_enabled: bool [default: false],
        // Ouverture automatique au jour et a l'heure reglés. A faux, le raid n'ouvre que
        // sur un lancement manuel depuis le dashboard.
        raid_auto_schedule: bool [default: true],
        // CLAN = les clans du serveur, par rôle Discord. RPG_GUILD = les guildes du jeu.
        raid_team_mode: text [default: "CLAN"],
        // Nom du boss de raid à ouvrir. Nul = tirage au sort parmi les boss actifs.
        raid_boss_name: text [nullable],
        // Ces trois valeurs ont été ramenées d'un facteur 0,766 lorsque la formule de dégâts
        // est passée à une atténuation par ratio : à réserve inchangée, le même raid aurait
        // demandé un tiers de coups en plus.
        // Réserve ajoutée par membre de l'équipe
        raid_health_per_member: int [default: 920],
        // Réserve minimale, pour une équipe minuscule
        raid_health_floor: int [default: 1915],
        // Réserve maximale, pour une équipe nombreuse
        raid_health_cap: int [default: 46000],
        raid_assaults_per_member: int [default: 3],
        // Assauts supplémentaires qu'un membre peut s'offrir par raid, potions comprises.
        // Sans plafond, un joueur fortuné abattrait le boss seul et l'enveloppe proportionnelle
        // à l'effectif ne voudrait plus rien dire.
        raid_bought_assaults_max: int [default: 3],
        // Part de l'enveloppe versée à une équipe qui n'abat pas son boss, en pourcentage.
        // Zéro ne récompense que la victoire. Trois heures d'assauts pour rien ne ramènent
        // personne la semaine suivante, mais l'échec ne doit pas payer autant que la victoire.
        raid_consolation_share: int [default: 25],
        raid_energy_cost: int [default: 25],
        // 0 = dimanche, 6 = samedi
        raid_weekday: int [default: 6],
        // Heure d'ouverture, sur le fuseau du serveur
        raid_hour: int [default: 20],
        raid_duration_hours: int [default: 24],
        // Récompenses réglées **par membre** : l'enveloppe d'une équipe suit son effectif, comme
        // sa réserve de points de vie, puis se partage entre les participants au prorata des
        // dégâts. Fixe, elle faisait de l'équipe d'une personne la seule façon rationnelle de jouer.
        raid_xp_reward: int [default: 60],
        raid_coin_reward: int [default: 45],
        raid_clan_points: int [default: 6],
        raid_announce: text [default: "CHANNEL"],
        raid_channel_id: text [nullable],
        raid_role_id: text [nullable],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "economy_configs_guildId_fkey",
    },
}
