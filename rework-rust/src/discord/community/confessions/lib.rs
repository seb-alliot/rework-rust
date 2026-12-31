//! The confessions on Discord: `/confession`, the buttons and the menus of the messages,
//! and the forms they open. What becomes of a confession is in `guild_confessions`.
mod buttons;
mod command;
mod forms;
mod manage;
mod sent;
mod texts;

use runique::prelude::Utc;
use twilight_model::guild::Permissions;

use discord_shared::{
    checks::failures::Failed,
    module::{Command, Component, CustomId, Module, SentForm},
    sending::calls::Call,
    server::servers,
};
use guild_confessions::posts::{Place, Target};

/// As in the registry of the modules.
const CONFESSIONS: &str = "confessions";
/// The module whose filters the texts go through.
const FILTERS: &str = "automod";

/// Opens the form: on the message of the panel, and under each confession.
const NEW: &str = "confess:new";
// Each is followed by what it is about: `c:{id}` for a confession, `r:{id}` for a reply.
const REPLY: &str = "confess:reply:";
/// Under the messages posted before the menu.
const MANAGE: &str = "confess:manage:";
const DELETE: &str = "confess:delete:";
/// The same in the menu of the staff.
const REMOVE: &str = "confess:remove:";
const REVEAL: &str = "confess:reveal:";
const REPORT: &str = "confess:report:";
const OPEN: &str = "confess:open:";
const CLOSE: &str = "confess:close:";
const APPROVE: &str = "confess:approve:";
const REFUSE: &str = "confess:refuse:";

/// Then who the form says will read the name: `staff` or `admin`.
const FORM: &str = "confess:form:";
/// Then the confession, and the same.
const REPLY_FORM: &str = "confess:replyform:";
const REVEAL_FORM: &str = "confess:revealform:";
const REPORT_FORM: &str = "confess:reportform:";

pub static MODULE: Module = Module {
    commands: &[Command::typed("confession", |call| {
        Box::pin(command::confession(call))
    })],
    registered_prefixes: &["confess:"],
    components: &[
        Component::button(CustomId::Is(NEW), |call| Box::pin(forms::open_new(call))),
        Component::button(CustomId::StartsWith(REPLY), |call| {
            Box::pin(forms::open_reply(call))
        }),
        Component::button(CustomId::StartsWith(MANAGE), |call| {
            Box::pin(manage::manage(call))
        }),
        Component::button(CustomId::StartsWith(DELETE), |call| {
            Box::pin(buttons::remove(call, DELETE))
        }),
        Component::button(CustomId::StartsWith(REMOVE), |call| {
            Box::pin(buttons::remove(call, REMOVE))
        }),
        Component::button(CustomId::StartsWith(REVEAL), |call| {
            Box::pin(forms::open_reveal(call))
        }),
        Component::button(CustomId::StartsWith(REPORT), |call| {
            Box::pin(forms::open_report(call))
        }),
        Component::button(CustomId::StartsWith(OPEN), |call| {
            Box::pin(buttons::switch_replies(call, OPEN, true))
        }),
        Component::button(CustomId::StartsWith(CLOSE), |call| {
            Box::pin(buttons::switch_replies(call, CLOSE, false))
        }),
        Component::button(CustomId::StartsWith(APPROVE), |call| {
            Box::pin(buttons::decide(call, APPROVE, true))
        }),
        Component::button(CustomId::StartsWith(REFUSE), |call| {
            Box::pin(buttons::decide(call, REFUSE, false))
        }),
    ],
    forms: &[
        SentForm::new(CustomId::StartsWith(FORM), |call| {
            Box::pin(sent::confession(call))
        }),
        SentForm::new(CustomId::StartsWith(REPLY_FORM), |call| {
            Box::pin(sent::reply(call))
        }),
        SentForm::new(CustomId::StartsWith(REVEAL_FORM), |call| {
            Box::pin(sent::reveal(call))
        }),
        SentForm::new(CustomId::StartsWith(REPORT_FORM), |call| {
            Box::pin(sent::report(call))
        }),
    ],
    ..Module::of(Some(CONFESSIONS))
};

fn place_of<'a>(call: &'a Call, guild_id: &'a str) -> Place<'a> {
    Place {
        engine: &call.engine,
        guild_id,
        lang: call.lang,
    }
}

/// What follows `prefix` in the name of a button or of a form.
fn target_in(custom_id: &str, prefix: &str) -> Option<Target> {
    Target::read(custom_id.strip_prefix(prefix)?)
}

fn has(call: &Call, needed: Permissions) -> bool {
    let member = call.member.as_ref();
    let permissions = member.and_then(|member| member.permissions);
    permissions.is_some_and(|permissions| permissions.intersects(needed))
}

fn is_admin(call: &Call) -> bool {
    has(call, Permissions::ADMINISTRATOR)
}

/// An administrator is one too.
fn is_moderator(call: &Call) -> bool {
    has(
        call,
        Permissions::ADMINISTRATOR | Permissions::MANAGE_MESSAGES,
    )
}

/// Whether the words the server refuses are looked for.
async fn is_filtered(call: &Call, guild_id: &str) -> Result<bool, Failed> {
    Ok(servers::runs(&call.engine, guild_id, FILTERS).await?)
}

/// In so many seconds, as Discord counts down to it.
fn in_seconds(seconds: i64) -> String {
    format!("<t:{}:R>", Utc::now().timestamp() + seconds)
}
