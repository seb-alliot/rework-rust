use runique::prelude::*;

model! {
    RpgProfile,
    table: "rpg_profiles",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],

        // Économie de base
        balance: int [default: 0],
        last_daily: timestamp [nullable],
        // Jours de /daily réclamés d'affilée : chaque jour de série majore la récompense.
        daily_streak: int [default: 0],
        last_work: timestamp [nullable],

        // Statistiques RPG.
        // IMPORTANT : `attack`/`defense`/`speed`/`maxHealth` sont les stats de BASE du personnage
        // (niveaux + points investis). Les bonus d'équipement, d'amélioration et de classe sont
        // calculés à la lecture par `getEffectiveStats` et ne sont JAMAIS écrits ici.
        level: int [default: 1],
        xp: int [default: 0],
        health: int [default: 100],
        max_health: int [default: 100],
        energy: int [default: 100],
        // Énergie max gagnée par ce joueur, au-dessus de celle du serveur (`EconomyConfig.maxEnergy`).
        bonus_max_energy: int [default: 0],
        // Bons de reconversion : chacun paie un changement de classe à la place des pièces.
        reclass_vouchers: int [default: 0],
        attack: int [default: 10],
        defense: int [default: 10],
        speed: int [default: 10],

        // Classe (WARRIOR | RANGER | MAGE), choisie à partir du niveau 5.
        class_name: text [nullable],
        // Points de caractéristiques gagnés à chaque niveau et non encore répartis.
        stat_points: int [default: 0],
        // Points d'arbre de compétences, distincts des points de caractéristiques : les
        // premiers achètent des nœuds, les seconds montent les stats de base. Les mélanger
        // ferait d'un arbre à embranchements un simple second curseur de statistiques.
        skill_points: int [default: 0],

        // Équipement équipé.
        // Les trois emplacements d'accessoire se débloquent au niveau (`ACCESSORY_SLOT_LEVELS`) :
        // `accessoryId` reste le premier, pour que les profils d'avant la migration gardent
        // l'accessoire qu'ils portaient sans aucune reprise de données.
        weapon_id: text [nullable],
        armor_id: text [nullable],
        accessory_id: text [nullable],
        accessory2_id: text [nullable],
        accessory3_id: text [nullable],
        potion_id: text [nullable],

        // Le niveau de forge et les enchantements ne vivent PLUS ici : ils appartiennent à
        // l'instance d'objet (`RpgItemInstance`), donc à l'objet possédé et non à l'emplacement.
        // Déséquiper puis rééquiper une arme conserve son +7 et ses enchantements, et améliorer
        // une babiole n'avantage plus l'arme légendaire qu'on glisse ensuite dans le même slot.

        // Combat & Pêche
        total_monsters_killed: int [default: 0],
        total_bosses_killed: int [default: 0],
        total_fish_caught: int [default: 0],
        last_fish: timestamp [nullable],
        last_battle: timestamp [nullable],
        last_boss_battle: timestamp [nullable],

        // Objets mis en favori, remontés en tête du sac et du menu des potions. Portés par le
        // profil et non par la ligne d'inventaire : celle-ci disparaît avec le dernier
        // exemplaire, et la potion rachetée perdrait son étoile.
        favorite_item_ids: array(text) [nullable, default: []],
        // Private messages of the market, turned off by the player.
        market_dm_enabled: bool [default: true],
        // Créature traquée, choisie dans le bestiaire. Pas de clé étrangère : un monstre global
        // personnalisé change de ligne, et la cible est relue par `findGuildMonsterById`.
        tracked_monster_id: text [nullable],

        // Titre porté : affiché en haut de la carte, et seul titre dont les bonus comptent.
        // En posséder plusieurs ne les cumule pas, sans quoi collectionner les titres
        // deviendrait le moyen le plus sûr de monter ses statistiques.
        active_title_id: Pk [nullable],

        // Hero look: colour, crest and headgear. NULL = original outfit.
        hero_cape: text [nullable],
        hero_crest: text [nullable],
        hero_headgear: text [nullable],

        // État de voyage
        is_traveling: bool [default: false],
        travel_destination: text [nullable],
        travel_duration_min: int [default: 0],
        travel_started_at: timestamp [nullable],
        last_event_at: timestamp [nullable],
        // Fin du dernier voyage résolu, sert de base au cooldown d'aventure
        last_travel_ended_at: timestamp [nullable],

        // Régénération d'énergie : horodatage dédié, distinct de `updatedAt`, pour que
        // les actions qui ne touchent pas l'énergie (pay, gambling, etc.) ne remettent
        // pas à zéro la fenêtre de calcul de la régénération.
        // Rempli par l'application à la création (Prisma : now()).
        last_energy_tick: timestamp [nullable],

        // Anti-abus jeux d'argent (dice/roulette/rps) : fenêtre glissante de 24h
        daily_bet_count: int [default: 0],
        daily_bet_window_start: timestamp [nullable],

        // Anti-abus transferts (/rpg-pay)
        last_transfer_at: timestamp [nullable],

        // Relations
        rpg_guild_id: Pk [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: RpgTitle via active_title_id [set_null, cascade] as "rpg_profiles_activeTitleId_fkey",
        belongs_to: RpgGuild via rpg_guild_id [set_null, cascade] as "rpg_profiles_rpgGuildId_fkey",
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_profiles_guildId_fkey",
        has_many: RpgSkillUnlock via rpg_profile_id as skill_unlocks,
        has_many: RpgInventoryItem via rpg_profile_id as inventory,
        has_many: RpgItemInstance via rpg_profile_id as item_instances,
        has_many: RpgProfileTitle via profile_id as titles,
    },
    meta: {
        unique_together: [
            (guild_id, user_id) as "rpg_profiles_guildId_userId_key",
        ],
        indexes: [
            (guild_id, balance) as "rpg_profiles_guildId_balance_idx",
            (guild_id, level, xp) as "rpg_profiles_guildId_level_xp_idx",
        ],
    },
}
