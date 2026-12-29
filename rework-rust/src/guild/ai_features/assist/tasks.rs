//! What the model may be asked from a page, word for word what the bot asked.
use guild_core::{access::InGuild, features::sections::Sections};

use crate::choices::{ANALYTICS, MANAGEMENT, MODERATION, WRITING};

pub struct Task {
    pub name: &'static str,
    /// Whose key it uses.
    pub module: &'static str,
    /// Seeing one of these sections is enough to ask for it.
    sections: &'static [&'static str],
    pub prompt: &'static str,
}

impl Task {
    pub fn named(name: &str) -> Option<&'static Self> {
        TASKS.iter().find(|task| task.name == name)
    }

    /// Whether the member may ask for it: a section without rules hides nothing.
    pub fn is_open_to(&self, member: &InGuild, sections: &Sections) -> bool {
        member.access.can_manage_settings() || self.sections.iter().any(|key| !sections.hides(key))
    }
}

pub static TASKS: [Task; 14] = [
    Task {
        name: "sanction_report",
        module: MODERATION,
        sections: &["sanctions"],
        prompt: "Rédige le motif détaillé d’un rapport de sanction à partir des éléments fournis \
                 : faits dans l’ordre, règle enfreinte, ton neutre et factuel, sans jugement sur \
                 la personne. Rends uniquement le motif.",
    },
    Task {
        name: "ban_appeal_summary",
        module: MODERATION,
        sections: &["ban_appeals"],
        prompt: "Résume un appel de bannissement pour le staff : ce que demande la personne, ses \
                 arguments, ce que l’historique confirme ou contredit, les points à éclaircir. Ne \
                 propose pas de décision.",
    },
    Task {
        name: "ban_appeal_reply",
        module: MODERATION,
        sections: &["ban_appeals"],
        prompt: "Rédige la réponse du staff à un appel de bannissement, adressée au membre, \
                 courte et courtoise. La décision est celle que donne la consigne ; sans \
                 consigne, demande les précisions qui manquent. Rends uniquement la réponse.",
    },
    Task {
        name: "transcript_summary",
        module: MODERATION,
        sections: &["logs", "tickets"],
        prompt: "Résume cette conversation Discord : sujet, déroulé en quelques points, ce qui a \
                 été décidé, ce qui reste à faire, et les passages qui posent un problème de \
                 modération s’il y en a.",
    },
    Task {
        name: "message_summary",
        module: MODERATION,
        sections: &["logs"],
        prompt: "Résume ces messages trouvés par une recherche : de quoi il est question, qui dit \
                 quoi, et les passages qui posent un problème de modération s’il y en a.",
    },
    Task {
        name: "application_summary",
        module: MANAGEMENT,
        sections: &["recruitment", "custom_forms"],
        prompt: "Résume cette candidature ou réponse de formulaire : points clés, forces, \
                 réserves, et questions à poser en entretien. Juge les réponses, jamais la \
                 personne ; ne tiens compte ni de l’âge, du genre, de l’origine ni d’aucun \
                 critère discriminatoire. Ne propose pas de décision.",
    },
    Task {
        name: "suggestion_reply",
        module: MANAGEMENT,
        sections: &["suggestions"],
        prompt: "Rédige le commentaire public du staff sur cette suggestion, en deux ou trois \
                 phrases, cohérent avec le statut indiqué. Rends uniquement le commentaire.",
    },
    Task {
        name: "staff_review",
        module: MANAGEMENT,
        sections: &["staff_directory", "analytics"],
        prompt: "Fais la synthèse de l’activité de l’équipe sur la période : tendances, qui porte \
                 la charge, où elle manque de monde, et deux ou trois actions. Les chiffres \
                 d’activité ne mesurent pas la qualité du travail : ne classe personne et ne \
                 désigne pas de fautif.",
    },
    Task {
        name: "pulse_summary",
        module: ANALYTICS,
        sections: &["dashboard"],
        prompt: "Explique la note de santé du serveur à son équipe : ce qui la tire vers le haut \
                 ou le bas, et au plus trois actions concrètes.",
    },
    Task {
        name: "announcement",
        module: WRITING,
        sections: &["welcome_goodbye", "embed_builder"],
        prompt: "Rédige ou réécris un message Discord (annonce, accueil, embed) selon la \
                 consigne. Garde le Markdown Discord, les mentions et les variables entre \
                 accolades comme {user} telles quelles. N’ajoute ni @everyone ni @here. Rends \
                 uniquement le message.",
    },
    Task {
        name: "auto_response",
        module: WRITING,
        sections: &["workflows"],
        prompt: "Rédige ou réécris le message qu’un automatisme du bot enverra sur Discord, \
                 court. Garde les variables entre accolades telles quelles. N’ajoute ni @everyone \
                 ni @here. Rends uniquement le message.",
    },
    Task {
        name: "rule",
        module: WRITING,
        sections: &["regulation"],
        prompt: "Rédige ou réécris un article du règlement d’un serveur Discord : clair, précis, \
                 applicable, sans menace. Rends uniquement le texte de l’article, sans titre.",
    },
    Task {
        name: "site_text",
        module: WRITING,
        sections: &["site"],
        prompt: "Rédige un texte pour une page du site d’une communauté : paragraphes courts \
                 séparés par une ligne vide, sans titre ni mise en forme Markdown. Rends \
                 uniquement le texte.",
    },
    Task {
        name: "daily_question",
        module: WRITING,
        sections: &["events"],
        prompt: "Propose une question du jour pour un serveur Discord. Rends exactement trois \
                 parties séparées par une ligne contenant seulement --- : la question ; les choix \
                 proposés, un par ligne (partie vide pour une question ouverte) ; les réponses \
                 attendues, une par ligne (partie vide s’il n’y en a pas). Rien d’autre.",
    },
];
