//! `/absent declarer`: the superior chosen is told, once the member confirmed an absence
//! whose end isn't known.
use std::sync::{Mutex, MutexGuard};

use runique::{prelude::*, translation::Lang};

use base_database::db::short_id;
use base_discord::{
    requests::messages::{Message, tell},
    server_content::{emojis::Emojis, server},
};
use base_locks::LockAnyway;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::{
        forms::{Form, TextField},
        panels::refusal,
    },
    sending::calls::{Call, CommandCall, FormCall, InteractionAddress},
};
use entities_team::{staff_absence as absence, staff_member as staff};
use guild_absences::{BAD_RECIPIENT, Declaration, declare};
use guild_core::language;

use guild_staff_file::{Team, line_of};

use crate::command::{refuse, refused, told_done};

/// The form that confirms an absence without an end; the rest of its name says which.
pub const FORM: &str = "absence-indeterminee-";
const CONFIRMATION: &str = "confirmation";
/// What the member must type.
const EXPECTED: &str = "INDETERMINE";
const ANSWERS_FOR: Duration = Duration::from_secs(90);

/// What the command says, kept while the member confirms.
struct Asked {
    /// The server of the team.
    guild_id: String,
    author: staff::Model,
    superior: Option<staff::Model>,
    superior_id: String,
    kind: String,
    reason: String,
    message: Option<String>,
    /// The day it starts, as typed.
    start: String,
    starts_at: NaiveDateTime,
    /// The day it ends, as typed; `None` when the member doesn't know.
    end: Option<(String, NaiveDateTime)>,
    notifies_on_mention: bool,
}

static WAITING: LazyLock<Mutex<HashMap<String, Asked>>> = LazyLock::new(Mutex::default);

fn waiting() -> MutexGuard<'static, HashMap<String, Asked>> {
    WAITING.lock_anyway()
}

pub async fn declare_from(
    call: &CommandCall,
    team: Team,
    author: staff::Model,
) -> Result<(), Failed> {
    let Some(superior) = call.member("superieur") else {
        return Ok(());
    };
    if superior.user.bot {
        return refuse(call, "superior_invalid").await;
    }
    let superior_id = superior.user.id.to_string();
    let superior = line_of(&team, &superior_id).await?;
    // The owner can receive an absence without being written in the staff.
    if superior.is_none() && !owns(&team.guild_id, &superior_id).await? {
        return refuse(call, "superior_notstaff").await;
    }

    let text = |name: &str| call.text(name).unwrap_or_default().to_string();
    let start = text("debut");
    let end = call.text("fin").map(|typed| (typed, day_in(typed)));
    let (Some(starts_at), None | Some((_, Some(_)))) = (day_in(&start), end) else {
        return refuse(call, "date_format").await;
    };
    let end = end.and_then(|(typed, day)| Some((typed.to_string(), day?)));
    if end
        .as_ref()
        .is_some_and(|(_, ends_at)| *ends_at < starts_at)
    {
        return refuse(call, "date_order").await;
    }

    let asked = Asked {
        guild_id: team.guild_id,
        author,
        superior,
        superior_id,
        kind: text("type"),
        reason: text("raison"),
        message: call.text("message").map(str::to_string),
        start,
        starts_at,
        end,
        notifies_on_mention: call.boolean("notifier_mention").unwrap_or(false),
    };
    if asked.end.is_none() {
        return ask_to_confirm(call, asked).await;
    }
    call.answer_later_privately().await?;
    write(call, &asked).await
}

async fn owns(guild_id: &str, user_id: &str) -> Result<bool, Failed> {
    let server = server::server(guild_id).await?;
    let server = server.as_ref().as_ref();
    Ok(server.is_some_and(|server| server.belongs_to(user_id)))
}

/// Midnight of a day written `YYYY-MM-DD`, in UTC.
fn day_in(typed: &str) -> Option<NaiveDateTime> {
    const LENGTH: usize = "YYYY-MM-DD".len();

    let typed = typed.trim();
    // Chrono takes shorter months and days too.
    let day = NaiveDate::parse_from_str(typed, "%Y-%m-%d").ok()?;
    let is_full = typed.len() == LENGTH && !typed.starts_with(['+', '-']);
    is_full.then(|| day.and_hms_opt(0, 0, 0))?
}

async fn ask_to_confirm(call: &CommandCall, asked: Asked) -> Result<(), Failed> {
    const LENGTH: u16 = EXPECTED.len() as u16;

    let name = format!("{FORM}{}", short_id());
    let word = |name: &str| said(call.lang, &format!("c1_absent_modal_{name}"));
    let confirmation = TextField::line(CONFIRMATION)
        .hint(EXPECTED)
        .at_least(LENGTH)
        .at_most(LENGTH);
    let form = Form::new(name.as_str(), word("title")).with(word("label"), confirmation);
    waiting().insert(name.clone(), asked);
    if let Err(failure) = call.open_form(&form).await {
        waiting().remove(&name);
        return Err(failure);
    }
    let expired = refused(call, "confirm_expired").await;
    tokio::spawn(give_up(call.address().clone(), name, expired));
    Ok(())
}

async fn give_up(address: InteractionAddress, name: String, expired: Message) {
    tokio::time::sleep(ANSWERS_FOR).await;
    if waiting().remove(&name).is_none() {
        return;
    }
    if let Err(error) = address.follow_up(&expired, true).await {
        tracing::debug!(error = %error.in_full(), "confirmation d'absence non refermée");
    }
}

/// The form is sent.
pub async fn confirm(call: &FormCall) -> Result<(), Failed> {
    let asked = waiting().remove(&call.custom_id);
    let Some(asked) = asked else {
        return refuse(call, "confirm_expired").await;
    };
    let typed = call.text(CONFIRMATION).unwrap_or_default();
    if typed.trim().to_uppercase() != EXPECTED {
        return refuse(call, "confirm_invalid").await;
    }
    call.answer_later_privately().await?;
    write(call, &asked).await
}

async fn write(call: &Call, asked: &Asked) -> Result<(), Failed> {
    let declaration = Declaration {
        away: &asked.author,
        superior: asked.superior.as_ref(),
        superior_id: &asked.superior_id,
        kind: &asked.kind,
        reason: &asked.reason,
        message: asked.message.as_deref(),
        starts_at: asked.starts_at,
        ends_at: asked.end.as_ref().map(|(_, ends_at)| *ends_at),
        notifies_on_mention: asked.notifies_on_mention,
    };
    let declared = match declare(&call.engine, &asked.guild_id, declaration).await {
        Ok(Some(declared)) => declared,
        Ok(None) => {
            let lang = language::spoken_on(&call.engine.db, &asked.guild_id).await;
            let title = said(call.lang, "c1_absent_generic_error_title");
            let why = lang.get(BAD_RECIPIENT);
            let refusal = refusal(&Emojis::of_discord().await, &title, &why);
            return call.edit_answer(&refusal).await;
        }
        Err(error) => {
            tracing::error!(%error, guild_id = asked.guild_id, "absence non déclarée");
            let failed = refused(call, "generic_error").await;
            return call.edit_answer(&failed).await;
        }
    };

    let mut values = vec![
        ("superiorId", asked.superior_id.as_str()),
        ("id", &declared.id),
    ];
    let text = match &asked.end {
        Some((end, _)) => {
            values.extend([("start", asked.start.as_str()), ("end", end)]);
            "declared_dated"
        }
        None => "declared_indefinite",
    };
    let answer = told_done(call, "declared_title", text, &values).await;
    call.edit_answer(&answer).await?;
    tell_superior(call, asked, &declared).await;
    Ok(())
}

/// Writes to the superior, whose conversation may be closed.
async fn tell_superior(call: &Call, asked: &Asked, declared: &absence::Model) {
    let lang = call.lang;
    let server = call.server_name().await;
    let origin = [("server", server.as_deref().unwrap_or_default())];
    let origin = said_with(lang, "y3_patch_sent_from", &origin);
    let author = format!("{} ({})", call.user_tag(), call.user_id);
    let text = summary(lang, asked, &author, &declared.id);
    let text = Emojis::of_discord().await.draw(&text);
    if let Err(refusal) = tell(&asked.superior_id, Message::text(text), &origin).await {
        let why = refusal.in_full();
        tracing::debug!(why, "supérieur non prévenu de l'absence");
    }
}

fn summary(lang: Lang, asked: &Asked, author: &str, absence_id: &str) -> String {
    let word = |name: &str| said(lang, &format!("c1_absent_dm_{name}"));
    let end = match &asked.end {
        Some((end, _)) => end.clone(),
        None => word("indefinite"),
    };
    let mut told = vec![
        ("label_staff", author),
        ("label_type", &asked.kind),
        ("label_start", &asked.start),
        ("label_end", &end),
        ("label_reason", &asked.reason),
    ];
    if let Some(message) = &asked.message {
        told.push(("label_message", message));
    }
    let told = told
        .into_iter()
        .map(|(label, value)| format!(":arrow: {}: {value}", word(label)));
    let lines = [format!(":news: {}", word("title"))]
        .into_iter()
        .chain(told)
        .chain([format!(":arrow: ID: {absence_id}")]);
    lines.collect::<Vec<_>>().join("\n")
}
