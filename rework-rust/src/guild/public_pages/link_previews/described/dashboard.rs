//! The pages of the dashboard: a link to one says where it leads, and nothing
//! of the server. Always in French, the language of the community: nothing
//! tells the one of who will read the link.
use runique::translation::Lang;

use super::{
    super::page::{ACCENT, Description, SITE_NAME, picture_of},
    FRENCH,
};

/// The colour and the words of a family of pages.
struct Family {
    accent: &'static str,
    text: &'static str,
}

const INSIGHTS: Family = Family {
    accent: "#34d399",
    text: "Statistiques, tendances et historique de ton serveur.",
};
const SECURITY: Family = Family {
    accent: "#f87171",
    text: "Anti-raid, filtres, sanctions : protège ton serveur sans effort.",
};
const ENGAGEMENT: Family = Family {
    accent: "#a78bfa",
    text: "Niveaux, clans, quêtes et événements pour faire vivre la communauté.",
};
const ECONOMY: Family = Family {
    accent: "#fbbf24",
    text: "Monnaie, boutique et marché : une économie clé en main.",
};
const COMMUNICATION: Family = Family {
    accent: "#38bdf8",
    text: "Annonces, embeds, formulaires et règlement, sans écrire une ligne de code.",
};
const TEAM: Family = Family {
    accent: "#2dd4bf",
    text: "Staff, tickets, recrutement et planning, au même endroit.",
};
const CONFIGURATION: Family = Family {
    accent: ACCENT,
    text: "Modules, salons, commandes et sauvegardes : ton serveur, à ta façon.",
};

/// Each section by the start of its address, its name and its family.
const SECTIONS: &[(&str, &str, &Family)] = &[
    ("/analytics", "Analytique", &INSIGHTS),
    ("/pulse", "Pulse", &INSIGHTS),
    ("/notifications", "Notifications", &INSIGHTS),
    ("/alerts", "Alertes du serveur", &INSIGHTS),
    ("/members", "Membres", &INSIGHTS),
    ("/invitations", "Invitations", &INSIGHTS),
    ("/logs", "Journaux Discord", &INSIGHTS),
    ("/message-search", "Recherche de messages", &INSIGHTS),
    ("/transcripts-list", "Transcriptions", &INSIGHTS),
    ("/activity", "Journal d'activité", &INSIGHTS),
    ("/events", "Événements", &ENGAGEMENT),
    ("/forms", "Formulaires", &COMMUNICATION),
    (
        "/security/quick-setup",
        "Sécurité - Démarrage rapide",
        &SECURITY,
    ),
    ("/security/anti-raid", "Sécurité - Anti-raid", &SECURITY),
    ("/security/filters", "Sécurité - Filtres", &SECURITY),
    ("/security/aegis", "Sécurité - AegisAI", &SECURITY),
    ("/security/accounts", "Sécurité - Comptes", &SECURITY),
    ("/security/sanctions", "Sécurité - Sanctions", &SECURITY),
    ("/security", "Sécurité", &SECURITY),
    ("/leveling", "Niveaux", &ENGAGEMENT),
    ("/prestige", "Prestige", &ENGAGEMENT),
    ("/seasons", "Saisons", &ENGAGEMENT),
    ("/reputation", "Réputation", &ENGAGEMENT),
    ("/clans", "Clans", &ENGAGEMENT),
    ("/drops", "Drops", &ENGAGEMENT),
    ("/economy-setup", "Économie - Démarrage rapide", &ECONOMY),
    ("/economy", "Économie", &ECONOMY),
    ("/marketplace", "Marché", &ECONOMY),
    ("/quests", "Quêtes", &ENGAGEMENT),
    ("/giveaways", "Giveaways", &ENGAGEMENT),
    ("/announcement", "Annonces", &COMMUNICATION),
    ("/reaction-roles", "Rôles par reaction", &COMMUNICATION),
    ("/triggers", "Déclencheurs", &COMMUNICATION),
    ("/suggestions", "Suggestions", &COMMUNICATION),
    ("/embed-builder", "Constructeur d'embeds", &COMMUNICATION),
    ("/regulation", "Règlement", &COMMUNICATION),
    ("/news", "Actualités", &COMMUNICATION),
    ("/fun", "Salons fun", &ENGAGEMENT),
    ("/social-networks", "Réseaux sociaux", &COMMUNICATION),
    ("/staff-management", "Gestion du staff", &TEAM),
    ("/recruitment", "Recrutement", &TEAM),
    ("/tickets", "Tickets", &TEAM),
    ("/tutoring", "Tutorat", &TEAM),
    ("/meetings", "Réunions", &TEAM),
    ("/planning", "Planning", &TEAM),
    ("/channel-links", "Liens de salons", &CONFIGURATION),
    ("/staff-server", "Serveurs staff", &TEAM),
    ("/management", "Centre de gestion", &CONFIGURATION),
    ("/modules", "Modules", &CONFIGURATION),
    ("/channel-health", "Santé des salons", &INSIGHTS),
    ("/channels-management", "Salons", &CONFIGURATION),
    ("/command-access", "Commandes", &CONFIGURATION),
    ("/settings", "Paramètres", &CONFIGURATION),
    ("/backups", "Sauvegardes", &CONFIGURATION),
    ("/schedules", "Tâches planifiées", &CONFIGURATION),
    ("/mcp-settings", "API & MCP", &CONFIGURATION),
    ("/custom-bot", "Bot personnalise", &CONFIGURATION),
    ("/setup", "Prise en main", &CONFIGURATION),
    ("/admin", "Administration", &CONFIGURATION),
    ("/profile", "Mon profil", &CONFIGURATION),
    ("/userSettings", "Préférences", &CONFIGURATION),
];

/// What a link to the page `path` of the dashboard says; `None` when it has no
/// such page.
pub(super) fn section(path: &str) -> Option<Description> {
    let is_in = |section: &str| {
        path.strip_prefix(section)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    // The longest one: `/security` would take `/security/filters` otherwise.
    let (_, name, family) = SECTIONS
        .iter()
        .filter(|(section, ..)| is_in(section))
        .max_by_key(|(section, ..)| section.len())?;
    let title = format!("{name} · {SITE_NAME}");
    Some(Description {
        picture: Some(picture_of(path, "section-fr")),
        picture_text: title.clone(),
        title,
        text: family.text.to_string(),
        accent: family.accent.to_string(),
        is_listed: false,
        ..Description::usual(Lang::from(FRENCH))
    })
}
