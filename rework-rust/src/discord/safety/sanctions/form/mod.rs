//! The form of a sanction, opened from the menu of a member or from their case.
// Bot: interactionHandler.ts, `buildSanctionReasonModal`.
pub mod sent;

use runique::{prelude::tokio, translation::Lang};

use base_discord::{requests::messages::Message, server_content::server};
use base_writing::sent_values::{cut_text, length};
use discord_shared::{
    checks::{failures::Failed, moderators::may_moderate},
    screens::forms::{CheckboxField, Form, TextField},
    sending::calls::{Call, ComponentCall},
};
use guild_moderation::bot_texts::said;

/// The menu of `command::from_menu`, then the member.
pub const CHOSEN: &str = "case:sanction_action:";
/// The buttons of a case: the member, then the sanction.
pub const ASKED: &str = "case:sanction:";
/// The form: the sanction, then the member.
pub const SENT: &str = "sanction_modal:";

/// The names of its fields.
const REASON: &str = "reason";
const DURATION: &str = "duration";
const REMOVES_INVITATIONS: &str = "delete_invites";

const LONGEST_NAME: usize = 20;

/// The sanctions a form gives.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Warn,
    TimeOut,
    Kick,
    Ban,
}

impl Kind {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "warn" => Self::Warn,
            "timeout" => Self::TimeOut,
            "kick" => Self::Kick,
            "ban" => Self::Ban,
            _ => return None,
        })
    }

    /// Its name in the form, then the text that names it.
    fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Warn => ("warn", "b1_sanction_label_warn"),
            Self::TimeOut => ("timeout", "b1_sanction_label_timeout"),
            Self::Kick => ("kick", "b1_sanction_label_kick"),
            Self::Ban => ("ban", "b1_sanction_label_ban"),
        }
    }

    /// Whether the invitations of the member can be removed with it.
    fn sends_away(self) -> bool {
        matches!(self, Self::Kick | Self::Ban)
    }
}

pub async fn open_from_menu(call: &ComponentCall) -> Result<(), Failed> {
    let user_id = call.custom_id.strip_prefix(CHOSEN).unwrap_or_default();
    let kind = call.values.first().and_then(|kind| Kind::named(kind));
    let (Some(guild_id), Some(kind)) = (call.guild_id.as_deref(), kind) else {
        return Ok(());
    };
    open(call, guild_id, user_id, kind, "sfm_no_permission").await
}

pub async fn open_from_case(call: &ComponentCall) -> Result<(), Failed> {
    let asked = call.custom_id.strip_prefix(ASKED).unwrap_or_default();
    let Some((user_id, kind)) = asked.split_once(':') else {
        return Ok(());
    };
    let Some(kind) = Kind::named(kind) else {
        return Ok(());
    };
    let Some(guild_id) = call.guild_id.as_deref() else {
        let refusal = Message::text(said(call.lang, "x2_ih_case_server_only", &[]));
        return call.answer_privately(&refusal).await;
    };
    open(call, guild_id, user_id, kind, "x2_ih_case_no_permission").await
}

/// Refuses who may not moderate with the text `refusal`.
async fn open(
    call: &Call,
    guild_id: &str,
    user_id: &str,
    kind: Kind,
    refusal: &str,
) -> Result<(), Failed> {
    // Discord only waits three seconds for a form.
    let (is_allowed, account) =
        tokio::join!(may_moderate(call, guild_id), server::ask_user(user_id));
    if !is_allowed? {
        let refusal = Message::text(said(call.lang, refusal, &[]));
        return call.answer_privately(&refusal).await;
    }
    let name = match account {
        Ok(Some(account)) => account.username,
        _ => said(call.lang, "sfm_unknown_user", &[]),
    };
    call.open_form(&drawn(kind, user_id, &name, call.lang))
        .await
}

fn drawn(kind: Kind, user_id: &str, name: &str, lang: Lang) -> Form {
    let (named, label) = kind.names();
    let title = said(lang, "sfm_title", &[("user", &shortened(name))]);
    let mut form = Form::new(format!("{SENT}{named}:{user_id}"), title);
    if kind == Kind::TimeOut {
        let field = TextField::line(DURATION)
            .hint(said(lang, "sfm_duration_placeholder", &[]))
            .at_most(50);
        form = form.with(said(lang, "sfm_duration_label", &[]), field);
    }
    let action = said(lang, label, &[]);
    let field = TextField::paragraph(REASON)
        .hint(said(lang, "sfm_reason_placeholder", &[]))
        .at_most(500);
    let label = said(lang, "sfm_reason_label", &[("action", &action)]);
    form = form.with(label, field);
    if kind.sends_away() {
        let label = said(lang, "sfm_delete_invites_label", &[]);
        form = form.with(label, CheckboxField::new(REMOVES_INVITATIONS));
    }
    form
}

fn shortened(name: &str) -> String {
    if length(name) <= LONGEST_NAME {
        name.to_string()
    } else {
        format!("{}...", cut_text(name, LONGEST_NAME - 3))
    }
}
