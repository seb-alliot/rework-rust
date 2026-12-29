//! What people type for a page without its name saying it: the words of its
//! address, its synonyms, then the name and the description of its module. As
//! `paletteSearch.ts` of the Svelte dashboard.
use guild_core::modules;
use tools::page::page_links::is_under;

/// For a page, its tabs and the pages under it.
const SYNONYMS: &[(&str, &str)] = &[
    (
        "/",
        "accueil home dashboard tableau de bord apercu overview",
    ),
    (
        "/custom-bot",
        "bot perso custom white label marque avatar nom domaine personnalise",
    ),
    (
        "/setup",
        "onboarding demarrage configuration installation premiers pas",
    ),
    ("/pulse", "sante score activite climat health"),
    ("/notifications", "inbox boite de reception alertes"),
    ("/members", "utilisateurs users fiche membre"),
    ("/invitations", "invites lien parrainage tracker"),
    ("/logs", "logs journal audit historique"),
    ("/forms", "formulaire candidature questionnaire"),
    ("/security", "securite moderation protection"),
    ("/security/aegis", "ia toxicite emotions filtre intelligent"),
    (
        "/security/sanctions",
        "ban kick mute timeout warn avertissement casier",
    ),
    ("/security/sanctions/appeals", "unban appel recours"),
    ("/economy", "argent monnaie coins boutique shop"),
    ("/rpg", "jeu donjon monstre tour peche"),
    ("/giveaways", "concours tirage lot"),
    ("/reaction-roles", "roles reaction boutons auto-roles"),
    ("/starboard", "etoiles star hall of fame"),
    ("/embed-builder", "embed message builder"),
    (
        "/banners",
        "banniere banner affiche image annonce giveaway evenement recrutement",
    ),
    ("/stickers", "sticker autocollant createur"),
    ("/posters", "affiche evenement calendrier image"),
    ("/role-colors", "couleur role palette pseudo"),
    (
        "/channel-names",
        "nom salon police emoji separateur renommer",
    ),
    ("/studio", "emoji badge tag icone role icon createur"),
    ("/regulation", "reglement regles rules charte"),
    ("/news", "flux rss actu youtube twitch"),
    ("/site", "site web page wiki blog"),
    ("/staff-management", "staff equipe moderateurs"),
    ("/recruitment", "candidature postuler recrutement"),
    ("/tickets", "support aide transcript"),
    ("/planning", "absences calendrier agenda reunion"),
    ("/doing-lists", "trello kanban taches todo suivi"),
    ("/channel-links", "cross serveur passerelle relais"),
    ("/channels-management", "salons auto thread fil sticky"),
    ("/command-access", "slash commandes permissions"),
    ("/backups", "sauvegarde restauration backup"),
    ("/schedules", "cron planifie automatique rappel"),
    (
        "/public-pages",
        "pages publiques apparence theme couleurs classement habillage personnaliser",
    ),
    (
        "/mcp-settings",
        "mcp ia ai claude chatgpt agent api cle token llm",
    ),
    (
        "/ai-features",
        "ia ai cle api anthropic openai mistral gemini groq openrouter intelligence artificielle modele",
    ),
    ("/webhooks", "webhook http integration evenements sortants"),
    (
        "/network",
        "reseau multi serveurs association regrouper rattacher principal",
    ),
    (
        "/billing",
        "abonnement paiement plus premium facture prix offre stripe",
    ),
    ("/userSettings", "parametres reglages compte langue theme"),
];

/// The module of each address, the longest first.
const MODULES: &[(&str, &str)] = &[
    ("/staff-management/discipline", "discipline"),
    ("/security/filters/nicknames", "nickname_moderation"),
    ("/security/sanctions/appeals", "ban_appeals"),
    ("/staff-management/roles", "staff_roles"),
    ("/staff-management/polls", "polls"),
    ("/security/verification", "security_verification"),
    ("/nickname-moderation", "nickname_moderation"),
    ("/channels-management", "auto_thread"),
    ("/security/sanctions", "sanctions"),
    ("/security/anti-raid", "raid_protection"),
    ("/security/accounts", "double_accounts"),
    ("/planning/absences", "absences"),
    ("/staff-management", "staff_directory"),
    ("/social-networks", "youtube"),
    ("/social-networks", "twitch"),
    ("/social-networks", "social_networks"),
    ("/command-access", "commands"),
    ("/reaction-roles", "reaction_roles"),
    ("/channel-health", "channel_health"),
    ("/embed-builder", "embed_builder"),
    ("/channel-links", "channel_links"),
    ("/staff-server", "staff_server"),
    ("/recruitment", "recruitment"),
    ("/doing-lists", "doing_lists"),
    ("/evaluations", "evaluations"),
    ("/tournaments", "tournaments"),
    ("/marketplace", "marketplace"),
    ("/archipelago", "archipelago"),
    ("/suggestions", "suggestions"),
    ("/reputation", "reputation"),
    ("/regulation", "regulation"),
    ("/wellbeing", "wellbeing"),
    ("/lotteries", "lottery"),
    ("/birthdays", "birthdays"),
    ("/confessions", "confessions"),
    ("/daily-questions", "events"),
    ("/giveaways", "giveaways"),
    ("/starboard", "starboard"),
    ("/site/wiki", "site_wiki"),
    ("/site/blog", "site_blog"),
    ("/campaigns", "campaigns"),
    ("/analytics", "analytics"),
    ("/workflows", "workflows"),
    ("/activity", "activity"),
    ("/tutoring", "tutoring"),
    ("/planning", "meetings"),
    ("/leveling", "leveling"),
    ("/prestige", "prestige"),
    ("/triggers", "workflows"),
    ("/modules", "modules"),
    ("/members", "members"),
    ("/profile", "profile"),
    ("/automod", "automod"),
    ("/seasons", "seasons"),
    ("/economy", "economy"),
    ("/tickets", "tickets"),
    ("/welcome", "welcome_goodbye"),
    ("/quests", "quests"),
    ("/events", "events"),
    ("/inbox", "inbox"),
    ("/clans", "clans"),
    ("/drops", "drops"),
    ("/forms", "custom_forms"),
    ("/pulse", "analytics"),
    ("/logs", "logs"),
    ("/news", "news"),
    ("/site", "site"),
    ("/fun", "fun"),
];

/// The words `path` is found by, besides its name.
pub fn words_of(path: &str) -> String {
    let mut words = path.replace(['/', '-'], " ");
    let synonyms = SYNONYMS
        .iter()
        .filter(|(page, _)| *page == path || (*page != "/" && is_under(path, page)));
    for (_, synonyms) in synonyms {
        words.push(' ');
        words.push_str(synonyms);
    }
    let module = MODULES
        .iter()
        .find(|(page, _)| is_under(path, page))
        .and_then(|(_, key)| modules::find(key));
    if let Some(module) = module {
        for told in [&module.name, &module.description] {
            words.push(' ');
            words.push_str(told);
        }
    }
    words
}
