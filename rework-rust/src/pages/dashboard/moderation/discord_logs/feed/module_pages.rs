//! The page a module of the logs leads to. The bot writes that name as it wants: one
//! that isn't here stays a text, never a dead link.
use guild_core::modules;

/// By the name of the module, in lower case.
const PAGES: &[(&str, &str)] = &[
    ("staff management", "/staff-management/members"),
    ("staff", "/staff-management/members"),
    ("staff_directory", "/staff-management/members"),
    ("discipline", "/staff-management/warnings"),
    ("dashboard", "/management"),
    ("économie", "/economy"),
    ("economy", "/economy"),
    ("sanctions", "/security/sanctions"),
    ("modération", "/security/sanctions"),
    ("moderation", "/security/sanctions"),
    ("clans", "/clans"),
    ("tickets", "/tickets"),
    ("invitations", "/invitations"),
    ("gestion des salons", "/channels-management"),
    ("salons", "/channels-management"),
    ("fun", "/fun"),
    ("confessions", "/confessions"),
    ("raidprotection", "/security/anti-raid"),
    ("mcp", "/mcp-settings"),
    ("sauvegardes", "/backups"),
    ("réputation", "/reputation"),
    ("règlement", "/regulation"),
    ("actualités", "/news"),
    ("news", "/news"),
    ("suggestions", "/suggestions"),
    ("planificateur", "/schedules"),
    ("leveling", "/leveling"),
    ("leaderboard", "/leveling"),
    ("giveaways", "/giveaways"),
    ("vérification", "/security/accounts/verification"),
    ("modération des pseudos", "/security/filters/nicknames"),
    ("membres", "/members"),
    ("campagnes", "/campaigns"),
    ("automod", "/security/filters"),
    ("seasons", "/seasons"),
    ("prestige", "/prestige"),
    ("announcement", "/announcement"),
    ("drops", "/drops"),
    ("antispam", "/security/filters"),
    ("auto-modération", "/security/filters"),
    ("mots bannis", "/security/filters"),
    ("automod des tags", "/security/filters/tags"),
    ("kotbo vision", "/security/anti-raid/vision"),
    ("ban_appeals", "/security/sanctions/appeals"),
    ("appeal", "/security/sanctions/appeals"),
    (
        "vérification de sécurité",
        "/security/accounts/verification",
    ),
    ("logs avancés", "/logs/settings"),
    ("logs", "/logs/settings"),
    ("messages", "/message-search"),
    ("commandes", "/command-access"),
    ("transcriptions", "/logs/transcripts"),
    ("audit logger", "/logs/audit"),
    ("securityaudit", "/security"),
    ("auto-thread", "/channels-management/auto-thread"),
    ("channel_health", "/channel-health"),
    ("configuration", "/setup"),
    ("reprise", "/migration"),
    ("accueil", "/announcement/experiments"),
    ("welcomethread", "/announcement/thread"),
    ("reactionroles", "/reaction-roles"),
    ("embedbuilder", "/embed-builder"),
    ("starboard", "/starboard"),
    ("starlight", "/starboard"),
    ("anniversaires", "/birthdays"),
    ("birthdays", "/birthdays"),
    ("events", "/events"),
    ("quests", "/quests"),
    ("loterie", "/lotteries"),
    ("lottery", "/lotteries"),
    ("tournois", "/tournaments"),
    ("tournaments", "/tournaments"),
    ("wrapped", "/wrapped"),
    ("recruitment", "/recruitment"),
    ("absences", "/planning/absence"),
    ("tutoring", "/tutoring"),
    ("listes de suivi", "/doing-lists"),
    ("members", "/members"),
    ("fiche membre", "/members"),
    ("invitelineage", "/invitations"),
    ("ghost members", "/analytics/ghosts"),
    ("twitch", "/social-networks/twitch"),
    ("youtube", "/social-networks/youtube"),
    ("github", "/social-networks/github"),
    ("hugging face", "/social-networks/huggingface"),
    ("workflows", "/triggers"),
    ("l'archipel", "/archipelago"),
    ("webhooks sortants", "/webhooks"),
    ("site", "/site"),
    ("pages publiques", "/public-pages"),
    ("custom bot", "/custom-bot"),
    ("mises à jour", "/updates"),
    ("notifications", "/notifications"),
    ("inbox", "/notifications"),
];

/// The words of an action, and the page they lead to.
type ActionPage = (&'static [&'static str], &'static str);

/// The modules under which the bot writes what is done on several pages: the first of
/// the words found in the action picks one, else it is the page of the module.
const PAGES_BY_ACTION: &[(&str, &[ActionPage])] = &[
    (
        "économie",
        &[
            (&["tour"], "/rpg/tour"),
            (&["joueur"], "/economy/players"),
            (&["monstre", "bestiaire"], "/rpg/bestiaire"),
            (&["donjon"], "/rpg/donjons"),
            (&["raid"], "/rpg/raid"),
            (&["quête"], "/rpg/quetes"),
            (&["titre"], "/rpg/titres"),
            (&["recette"], "/rpg/recettes"),
            (&["voyage"], "/rpg/aventures"),
            (&["guilde"], "/rpg/guildes"),
            (&["poisson", "pêche"], "/rpg/peche"),
            (&["boutique", "prix rpg"], "/economy/items"),
        ],
    ),
    (
        "staff management",
        &[
            (&["réunion"], "/planning/meeting"),
            (&["absence"], "/planning/absence"),
            (&["appel"], "/planning/call"),
            (&["tâche"], "/planning/task"),
            (&["avertissement"], "/staff-management/warnings"),
            (&["blacklist"], "/staff-management/blacklist"),
            (&["sondage"], "/staff-management/polls"),
            (
                &["rôle", "hiérarchie", "habilitation"],
                "/staff-management/roles",
            ),
            (&["rapport tuteur"], "/tutoring"),
        ],
    ),
    (
        "membres",
        &[(&["compte lié", "compte principal"], "/security/accounts")],
    ),
    (
        "automod",
        &[
            (&["aegis"], "/security/aegis"),
            (&["emoji"], "/security/filters/emojis"),
        ],
    ),
    (
        "gestion des salons",
        &[
            (&["sticky"], "/channels-management/sticky"),
            (&["temporaire", "vocaux"], "/channels-management/temp-voice"),
        ],
    ),
    ("dashboard", &[(&["commandes"], "/command-access")]),
    (
        "configuration",
        &[(&["accès"], "/management/acces"), (&["module"], "/modules")],
    ),
];

/// These only count at the end of a word (`tour`, not `tournoi`), or at the start of the
/// action.
fn is_said(word: &str, action: &str) -> bool {
    match word {
        "tour" => action.match_indices(word).any(|(at, _)| {
            let after = action[at + word.len()..].chars().next();
            after.is_none_or(|letter| !letter.is_ascii_alphanumeric() && letter != '_')
        }),
        "rapport tuteur" => action.starts_with(word),
        _ => action.contains(word),
    }
}

/// The path of the page, for `action` done in `module`.
pub fn page_of(module: &str, action: &str) -> Option<&'static str> {
    let module = module.trim().to_lowercase();
    let action = action.to_lowercase();
    let by_action = PAGES_BY_ACTION
        .iter()
        .filter(|(name, _)| *name == module)
        .flat_map(|(_, pages)| pages.iter())
        .find(|(words, _)| words.iter().any(|word| is_said(word, &action)))
        .map(|(_, page)| *page);
    by_action
        .or_else(|| {
            let page = PAGES.iter().find(|(name, _)| *name == module);
            page.map(|(_, page)| *page)
        })
        // Turning a module on or off writes its key.
        .or_else(|| modules::find(&module)?.settings_path.as_deref())
}

const COLORS: [&str; 16] = [
    "#b23a2e", "#c2410c", "#7c3aed", "#4338ca", "#a4510a", "#17703c", "#0f766e", "#1d4ed8",
    "#be185d", "#a16207", "#9333ea", "#4d7c0f", "#475569", "#0e7490", "#0369a1", "#6d28d9",
];

/// The color of a module, or of someone: always the same for a name.
pub fn color_of(name: &str) -> &'static str {
    let name = name.trim().to_lowercase();
    let hash = name.chars().fold(0_u32, |hash, letter| {
        let first = letter.encode_utf16(&mut [0; 2])[0];
        hash.wrapping_mul(31).wrapping_add(u32::from(first))
    });
    COLORS[hash as usize % COLORS.len()]
}
