//! What can be done with a thread (`runThreadAction`): who may, what Discord and the rows
//! are told, and what the journal keeps of it.
pub mod claiming;
mod members;
mod state;

use runique::{prelude::tracing, translation::Lang};

use super::{Here, either, journal};
use base_writing::format::mentions;
use discord_shared::{checks::failures::Failed, language::said_with};
use guild_channels::threads::thread_panels::applied::{AppliedPanel, PanelButton};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Rename,
    Close,
    Reopen,
    Lock,
    Unlock,
    Slowmode,
    Pin,
    Tags,
    Resolve,
    Add,
    Remove,
    Ban,
    Unban,
    Trust,
    Untrust,
    Transfer,
    Claim,
}

impl Action {
    /// In the order the menu shows them.
    pub const ALL: [Self; 17] = [
        Self::Rename,
        Self::Close,
        Self::Reopen,
        Self::Lock,
        Self::Unlock,
        Self::Slowmode,
        Self::Pin,
        Self::Tags,
        Self::Resolve,
        Self::Add,
        Self::Remove,
        Self::Ban,
        Self::Unban,
        Self::Trust,
        Self::Untrust,
        Self::Transfer,
        Self::Claim,
    ];

    /// As the messages already posted and the command name it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Rename => "rename",
            Self::Close => "close",
            Self::Reopen => "reopen",
            Self::Lock => "lock",
            Self::Unlock => "unlock",
            Self::Slowmode => "slowmode",
            Self::Pin => "pin",
            Self::Tags => "tags",
            Self::Resolve => "resolve",
            Self::Add => "add",
            Self::Remove => "remove",
            Self::Ban => "ban",
            Self::Unban => "unban",
            Self::Trust => "trust",
            Self::Untrust => "untrust",
            Self::Transfer => "transfer",
            Self::Claim => "claim",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|action| action.name() == name)
    }

    /// The one a custom identifier names after `prefix`.
    pub fn after(prefix: &str, custom_id: &str) -> Option<Self> {
        Self::named(custom_id.strip_prefix(prefix)?)
    }

    pub fn label(self, lang: Lang) -> String {
        let (fr, en) = match self {
            Self::Rename => ("Renommer", "Rename"),
            Self::Close => ("Fermer", "Close"),
            Self::Reopen => ("Rouvrir", "Reopen"),
            Self::Lock => ("Verrouiller", "Lock"),
            Self::Unlock => ("Déverrouiller", "Unlock"),
            Self::Slowmode => ("Mode lent", "Slowmode"),
            Self::Pin => ("Épingler un message", "Pin a message"),
            Self::Tags => ("Changer les tags", "Change tags"),
            Self::Resolve => ("Marquer résolu", "Mark resolved"),
            Self::Add => ("Ajouter des membres", "Add members"),
            Self::Remove => ("Retirer des membres", "Remove members"),
            Self::Ban => ("Bannir du fil", "Ban from thread"),
            Self::Unban => ("Débannir", "Unban"),
            Self::Trust => ("Membres de confiance", "Trusted members"),
            Self::Untrust => ("Retirer la confiance", "Remove trust"),
            Self::Transfer => ("Transférer le fil", "Transfer the thread"),
            Self::Claim => ("Réclamer le fil", "Claim the thread"),
        };
        either(lang, fr, en)
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Self::Rename => "✏️",
            Self::Close => "🔒",
            Self::Reopen => "🔓",
            Self::Lock => "⛔",
            Self::Unlock | Self::Resolve => "✅",
            Self::Slowmode => "🐢",
            Self::Pin => "📌",
            Self::Tags => "🏷️",
            Self::Add => "➕",
            Self::Remove => "➖",
            Self::Ban => "🚫",
            Self::Unban => "♻️",
            Self::Trust => "🤝",
            Self::Untrust => "🫥",
            Self::Transfer => "👑",
            Self::Claim => "🙋",
        }
    }
}

/// What the member is told of it.
pub struct Outcome {
    pub is_done: bool,
    pub told: String,
    /// Those it changed something for.
    members: Vec<String>,
}

impl Outcome {
    pub fn refused(told: String) -> Self {
        Self {
            is_done: false,
            told,
            members: Vec::new(),
        }
    }

    pub fn done(told: String) -> Self {
        Self::done_to(Vec::new(), told)
    }

    fn done_to(members: Vec<String>, told: String) -> Self {
        Self {
            is_done: true,
            told,
            members,
        }
    }
}

/// An action the member may do.
struct Asked<'a> {
    here: &'a Here<'a>,
    action: Action,
    /// The one that opened the thread; `None` once it is gone.
    button: Option<&'a PanelButton>,
    /// For the journal of Discord.
    reason: String,
}

impl Asked<'_> {
    fn says(&self, fr: impl Into<String>, en: impl Into<String>) -> String {
        either(self.here.call.lang, fr, en)
    }

    fn refuses(&self, fr: &str, en: &str) -> Outcome {
        Outcome::refused(self.says(fr, en))
    }
}

/// `values`: a name, a delay, a message, members or tags, as the action asks. What Discord
/// refuses is told as such; a failure of the database isn't Discord's.
pub async fn run(here: &Here<'_>, action: Action, values: &[String]) -> Result<Outcome, Failed> {
    let call = here.call;
    let lang = call.lang;
    if !here.allows(action) {
        return Ok(Outcome::refused(not_allowed(lang, action)));
    }
    let db = &call.engine.db;
    let panel = AppliedPanel::find(db, here.guild_id, &here.record.panel_id).await?;
    let tag = call.user_tag();
    let asked = Asked {
        here,
        action,
        button: panel
            .as_ref()
            .and_then(|panel| panel.button(&here.record.button_id)),
        reason: said_with(
            lang,
            "y6_tpanel_reason_action",
            &[("action", &action.label(lang)), ("tag", &tag)],
        ),
    };
    let outcome = match done(&asked, values).await {
        Err(Failed::Discord(error)) => {
            let thread_id = here.thread_id;
            tracing::error!(%error, thread_id, ?action, "action impossible sur le fil");
            return Ok(asked.refuses(
                "Discord a refusé l’action : vérifie que le bot a « Gérer les fils » dans ce salon.",
                "Discord refused the action: check the bot has “Manage Threads” in this channel.",
            ));
        }
        outcome => outcome?,
    };
    if outcome.is_done
        && let Some(panel) = &panel
    {
        note(here, panel, action, &outcome.members).await;
    }
    Ok(outcome)
}

async fn done(asked: &Asked<'_>, values: &[String]) -> Result<Outcome, Failed> {
    match asked.action {
        Action::Rename => state::rename(asked, values).await,
        Action::Close => state::close(asked).await,
        Action::Reopen => state::reopen(asked).await,
        Action::Lock => state::lock(asked, true).await,
        Action::Unlock => state::lock(asked, false).await,
        Action::Slowmode => state::slow_down(asked, values).await,
        Action::Pin => state::pin(asked, values).await,
        Action::Tags => state::change_tags(asked, values).await,
        Action::Resolve => state::resolve(asked).await,
        Action::Add => members::add(asked, values).await,
        Action::Remove => members::remove(asked, values).await,
        Action::Ban => members::ban(asked, values).await,
        Action::Unban => members::unban(asked, values).await,
        Action::Trust => members::trust(asked, values).await,
        Action::Untrust => members::untrust(asked, values).await,
        Action::Transfer => members::transfer(asked, values).await,
        Action::Claim => claiming::claim(asked).await,
    }
}

fn not_allowed(lang: Lang, action: Action) -> String {
    if action == Action::Claim {
        return either(
            lang,
            "Ce fil est déjà à toi.",
            "This thread is already yours.",
        );
    }
    either(
        lang,
        "Seuls le propriétaire du fil, ses membres de confiance et les modérateurs peuvent faire ça.",
        "Only the thread owner, their trusted members and moderators can do that.",
    )
}

async fn note(here: &Here<'_>, panel: &AppliedPanel, action: Action, members: &[String]) {
    let lang = here.call.lang;
    let mut lines = vec![
        (
            either(lang, "Fil", "Thread"),
            format!("<#{}>", here.thread_id),
            true,
        ),
        (
            either(lang, "Par", "By"),
            format!("<@{}>", here.call.user_id),
            true,
        ),
    ];
    if !members.is_empty() {
        lines.push((either(lang, "Membres", "Members"), mentions(members), false));
    }
    journal::note(here.guild_id, panel, action.label(lang), lines).await;
}
