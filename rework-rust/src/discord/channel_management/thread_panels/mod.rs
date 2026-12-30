//! The panels whose buttons open threads (`threadPanel.ts`, `threadPanelService.ts`): the
//! member who opens one owns it, may share it with those they trust, and somebody else
//! claims it once they are gone.
//!
//! The bot creates the threads, so Discord only lets the moderators manage them: every
//! action goes through here, which checks the rights of the member first.
mod actions;
pub mod command;
mod creation;
mod intruders;
mod join_requests;
mod journal;
mod manage;
mod opening;
mod screens;

use runique::{prelude::tracing, translation::Lang};
use twilight_model::{channel::message::MessageFlags, guild::Permissions};

use self::actions::{Action, Outcome};
use base_discord::requests::messages::Message;
use discord_shared::{
    calls::{Call, ComponentCall, FormCall},
    failures::Failed,
    servers,
};
use guild_channels::threads::thread_panels::opened::{self, PanelThread};

pub use intruders::on_message;

// The messages already posted hold these names.
/// Then the panel and its button, as the form they open.
pub const OPEN: &str = "tpanel:open:";
pub const FORM: &str = "tpanel:form:";
pub const MANAGE: &str = "tpanel:manage";
pub const CLOSE: &str = "tpanel:close";
pub const RESOLVE: &str = "tpanel:resolve";
pub const CLAIM: &str = "tpanel:claim";
/// The menu of what can be done, then what each choice asks: a text, values or members.
pub const ACT: &str = "tpanel:act";
pub const TEXT_OF: &str = "tpanel:m:";
pub const VALUES_OF: &str = "tpanel:s:";
pub const MEMBERS_OF: &str = "tpanel:u:";
/// Then the thread.
pub const JOIN: &str = "tpanel:join:";
/// Then the answer, and the member who asked.
pub const ANSWER: &str = "tpanel:jr:";

const VALUE: &str = "value";
/// A forum post has no more tags.
const MOST_TAGS: usize = 5;

fn either(lang: Lang, fr: impl Into<String>, en: impl Into<String>) -> String {
    match lang {
        Lang::Fr => fr.into(),
        _ => en.into(),
    }
}

fn mentions(member_ids: &[String]) -> String {
    let mentions: Vec<String> = member_ids.iter().map(|id| format!("<@{id}>")).collect();
    mentions.join(", ")
}

/// Runs `work` where the module is on: the registry doesn't name these buttons, so nothing
/// stopped them before. The TypeScript bot says nothing either where it is off.
async fn guarded(
    call: &Call,
    work: impl Future<Output = Result<(), Failed>>,
) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    if !servers::runs(&call.engine, guild_id, crate::AUTO_THREAD).await? {
        return Ok(());
    }
    let Err(failure) = work.await else {
        return Ok(());
    };
    if !failure.is_expired() {
        let told = either(
            call.lang,
            "❌ Une erreur est survenue, réessaie dans un instant.",
            "❌ Something went wrong, try again in a moment.",
        );
        let told = Message::text(told);
        // Over the menu that was used: what it offers may no longer hold.
        let answered = if call.has_begun() {
            call.edit_answer(&told.with_components(Vec::new())).await
        } else {
            call.answer_privately(&told).await
        };
        if let Err(error) = answered {
            tracing::warn!(%error, "échec non annoncé");
        }
    }
    Err(failure)
}

pub async fn open(call: &ComponentCall) -> Result<(), Failed> {
    guarded(call, opening::open(call)).await
}

pub async fn form_sent(call: &FormCall) -> Result<(), Failed> {
    guarded(call, creation::form_sent(call)).await
}

pub async fn ask_to_join(call: &ComponentCall) -> Result<(), Failed> {
    guarded(call, join_requests::ask(call)).await
}

pub async fn answer_request(call: &ComponentCall) -> Result<(), Failed> {
    guarded(call, join_requests::answer(call)).await
}

pub async fn manage(call: &ComponentCall) -> Result<(), Failed> {
    guarded(call, manage::show(call)).await
}

pub async fn choose(call: &ComponentCall) -> Result<(), Failed> {
    guarded(call, screens::choose(call)).await
}

pub async fn close(call: &ComponentCall) -> Result<(), Failed> {
    guarded(call, act_from(call, Some(Action::Close))).await
}

pub async fn resolve(call: &ComponentCall) -> Result<(), Failed> {
    guarded(call, act_from(call, Some(Action::Resolve))).await
}

pub async fn claim(call: &ComponentCall) -> Result<(), Failed> {
    guarded(call, act_from(call, Some(Action::Claim))).await
}

pub async fn values_chosen(call: &ComponentCall) -> Result<(), Failed> {
    use Action::{Slowmode, Tags, Unban, Untrust};

    let action = Action::after(VALUES_OF, &call.custom_id);
    let action = action.filter(|one| matches!(one, Slowmode | Tags | Unban | Untrust));
    guarded(call, act_from(call, action)).await
}

pub async fn members_chosen(call: &ComponentCall) -> Result<(), Failed> {
    use Action::{Add, Ban, Remove, Transfer, Trust};

    let action = Action::after(MEMBERS_OF, &call.custom_id);
    let action = action.filter(|one| matches!(one, Add | Remove | Ban | Trust | Transfer));
    guarded(call, act_from(call, action)).await
}

pub async fn text_sent(call: &FormCall) -> Result<(), Failed> {
    guarded(call, async {
        let action = Action::after(TEXT_OF, &call.custom_id);
        let action = action.filter(|one| matches!(one, Action::Rename | Action::Pin));
        let (Some(action), Some(here)) = (action, Here::or_tell(call, false).await?) else {
            return Ok(());
        };
        let value = call.text(VALUE).unwrap_or_default().to_string();
        act(&here, false, action, &[value]).await
    })
    .await
}

/// Does `action` with what was chosen in the menu.
async fn act_from(call: &ComponentCall, action: Option<Action>) -> Result<(), Failed> {
    let is_over = is_private(call);
    let (Some(action), Some(here)) = (action, Here::or_tell(call, is_over).await?) else {
        return Ok(());
    };
    act(&here, is_over, action, &call.values).await
}

/// Tells Discord first that an answer comes: closing a thread may take a while.
async fn act(
    here: &Here<'_>,
    is_over_message: bool,
    action: Action,
    values: &[String],
) -> Result<(), Failed> {
    let call = here.call;
    if is_over_message {
        call.update_later().await?;
    } else {
        call.answer_later_privately().await?;
    }
    let outcome = actions::run(here, action, values).await?;
    call.edit_answer(&told(&outcome)).await
}

fn told(outcome: &Outcome) -> Message {
    let mark = if outcome.is_done { "✅" } else { "❌" };
    // Over the menu, which goes away.
    Message::text(format!("{mark} {}", outcome.told)).with_components(Vec::new())
}

/// Whether the button is on a message only its member sees: the answer takes its place.
fn is_private(call: &ComponentCall) -> bool {
    let flags = call.message.as_ref().and_then(|message| message.flags);
    flags.is_some_and(|flags| flags.contains(MessageFlags::EPHEMERAL))
}

/// The two parts of what follows `prefix`: a panel and its button.
fn two_after<'a>(prefix: &str, custom_id: &'a str) -> Option<(&'a str, &'a str)> {
    custom_id.strip_prefix(prefix)?.split_once(':')
}

/// A thread of a panel, where the member does something.
struct Here<'a> {
    call: &'a Call,
    guild_id: &'a str,
    thread_id: &'a str,
    record: PanelThread,
}

impl<'a> Here<'a> {
    /// `None` out of the threads of the panels.
    async fn read(call: &'a Call) -> Result<Option<Self>, Failed> {
        let place = call.place().filter(|place| place.is_thread);
        let (Some(guild_id), Some(place)) = (call.guild_id.as_deref(), place) else {
            return Ok(None);
        };
        let thread_id = place.channel_id;
        let record = opened::find(&call.engine.db, thread_id).await?;
        Ok(record.map(|record| Self {
            call,
            guild_id,
            thread_id,
            record,
        }))
    }

    /// [`Self::read`]; the member is told when there is none.
    async fn or_tell(call: &'a Call, is_over_message: bool) -> Result<Option<Self>, Failed> {
        let here = Self::read(call).await?;
        if here.is_none() {
            let refusal = told(&Outcome::refused(not_of_panel(call.lang)));
            if is_over_message {
                call.update(refusal).await?;
            } else {
                call.answer_privately(&refusal).await?;
            }
        }
        Ok(here)
    }

    fn trusted(&self) -> &[String] {
        self.record.trusted_ids.as_deref().unwrap_or_default()
    }

    fn banned(&self) -> &[String] {
        self.record.banned_ids.as_deref().unwrap_or_default()
    }

    fn is_banned(&self, member_id: &str) -> bool {
        self.banned().iter().any(|id| id == member_id)
    }

    fn is_owner(&self) -> bool {
        self.record.owner_id == self.call.user_id
    }

    /// Whether the member may do `action`: what says who manages the thread is left to its
    /// owner and to the moderators.
    fn allows(&self, action: Action) -> bool {
        if action == Action::Claim {
            return !self.is_owner();
        }
        let is_about_owner = matches!(action, Action::Trust | Action::Untrust | Action::Transfer);
        self.is_owner()
            || manages_threads(self.call)
            || (!is_about_owner && self.trusted().contains(&self.call.user_id))
    }
}

/// Whether Discord lets the member manage the threads of the channel.
fn manages_threads(call: &Call) -> bool {
    let member = call.member.as_ref();
    let permissions = member.and_then(|member| member.permissions);
    permissions.is_some_and(|permissions| {
        permissions.intersects(Permissions::ADMINISTRATOR | Permissions::MANAGE_THREADS)
    })
}

fn not_of_panel(lang: Lang) -> String {
    either(
        lang,
        "Ce fil n’a pas été ouvert par un panneau de discussion.",
        "This thread wasn’t opened by a discussion panel.",
    )
}
