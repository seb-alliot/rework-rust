//! The panel: the steps, then one of them with what sets it.
use runique::{
    prelude::tracing,
    translation::{Lang, with_lang},
};
use twilight_model::guild::Permissions;

use base_discord::{
    requests::messages::{
        Embed, Message,
        components::{Button, Component, Style},
        menus::{Asked, Choice, Menu},
    },
    server_content::emojis::PartialEmoji,
};
use base_settings::SETTINGS;
use base_writing::sent_values::{cut_text, length};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::{PRIMARY, SUCCESS, WARNING},
    sending::calls::{Call, CommandCall, ComponentCall},
};
use guild_setup::{Progress, Step};

use super::{
    PREFIX,
    changes::{self, Chosen, TIMEZONES},
    security, security_tools,
};

const GROUPS: [&str; 3] = ["essentiel", "moderation", "engagement"];
const SECURITY: &str = "security";
const TICKET_QUOTAS: &str = "ticket-quotas";
/// Discord takes no more choices in a menu, nor longer ones.
const MOST_CHOICES: usize = 25;
const LONGEST_CHOICE: usize = 100;

pub async fn open(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let home = with_lang(call.lang, home(call, guild_id)).await?;
    call.edit_answer(&home).await
}

/// Any button and any menu of the panel.
pub async fn answer(call: &ComponentCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    // A server can open the command to others than its administrators.
    if !may_set_up(call) {
        let refusal = said(call.lang, "setup_denied");
        return call.answer_privately(&Message::text(refusal)).await;
    }
    // Channels and roles may be made: Discord wouldn't wait.
    call.update_later().await?;
    let message = with_lang(call.lang, answered(call, guild_id)).await?;
    call.update(message).await
}

fn may_set_up(call: &Call) -> bool {
    let own = call.member.as_ref().and_then(|member| member.permissions);
    own.is_some_and(|own| own.intersects(Permissions::ADMINISTRATOR | Permissions::MANAGE_GUILD))
}

async fn answered(call: &ComponentCall, guild_id: &str) -> Result<Message, Failed> {
    let asked = call.custom_id.strip_prefix(PREFIX).unwrap_or_default();
    let (verb, about) = asked.split_once(':').unwrap_or((asked, ""));
    let value = call.values.first().map(String::as_str);
    let (key, done) = match (verb, value) {
        ("step", _) => return step(call, guild_id, about, None).await,
        ("open", Some(key)) => return step(call, guild_id, key, None).await,
        ("set", Some(value)) => {
            let changed = changes::choose(call, guild_id, about, value).await;
            (about, changed)
        }
        ("act", _) => {
            let key = if about == TICKET_QUOTAS {
                TICKET_QUOTAS
            } else {
                SECURITY
            };
            (key, changes::act(call, guild_id, about).await)
        }
        ("sec", _) => {
            let set = security_tools::set_up(call, guild_id, about).await;
            (SECURITY, set.map(|told| format!("✨ {told}")))
        }
        _ => return home(call, guild_id).await,
    };
    let notice = done.unwrap_or_else(|failure| {
        tracing::warn!(?failure, guild_id, asked, "réglage de /setup refusé");
        let why = failure.said();
        format!(
            "⚠️ {}",
            why.unwrap_or_else(|| said(call.lang, "setup_action_failed"))
        )
    });
    step(call, guild_id, key, Some(&notice)).await
}

/// The label or the reason of a step.
fn of_step(lang: Lang, key: &str, what: &str) -> String {
    said(
        lang,
        &format!("setup_step_{}_{what}", key.replace('-', "_")),
    )
}

fn emoji_of(key: &str) -> &'static str {
    match key {
        "logs" => "📜",
        "moderator-role" => "🛡️",
        "timezone" => "🕒",
        "regulation" => "📘",
        SECURITY => "🔐",
        "sanction-alerts" => "🚨",
        "tickets" => "🎫",
        TICKET_QUOTAS => "🎟️",
        "welcome" => "👋",
        _ => "",
    }
}

/// The steps something can be set in: the bot is always on the server already.
fn to_set(progress: &Progress) -> Vec<Step<'_>> {
    let mut steps = progress.steps();
    steps.retain(|step| step.key != "installed");
    steps
}

fn unknown_server(lang: Lang) -> Message {
    Message::embed(Embed {
        color: WARNING,
        description: Some(said(lang, "setup_unknown_guild")),
        ..Embed::default()
    })
    .with_components(Vec::new())
}

async fn home(call: &Call, guild_id: &str) -> Result<Message, Failed> {
    let lang = call.lang;
    let Some(progress) = Progress::read(&call.engine.db, guild_id).await? else {
        return Ok(unknown_server(lang));
    };
    let steps = to_set(&progress);
    let (done, total) = (steps.iter().filter(|step| step.done).count(), steps.len());
    let mut lines = vec![
        said(lang, "setup_home_intro"),
        String::new(),
        format!("{}  **{done}/{total}**", bar(done, total)),
    ];
    let mark = |step: &Step| if step.done { "✅" } else { "⬜" };
    for group in GROUPS {
        lines.push(String::new());
        lines.push(format!(
            "**{}**",
            said(lang, &format!("setup_group_{group}"))
        ));
        lines.extend(steps.iter().filter(|step| step.group == group).map(|step| {
            let label = of_step(lang, step.key, "label");
            format!("{} {} {label}", mark(step), emoji_of(step.key))
        }));
    }
    if done == total {
        lines.push(String::new());
        lines.push(said(lang, "setup_home_all_done"));
    }
    let choices = steps.iter().map(|step| Choice {
        label: clipped(&of_step(lang, step.key, "label")),
        value: step.key.to_owned(),
        description: Some(clipped(&of_step(lang, step.key, "why"))),
        emoji: PartialEmoji::written(mark(step)),
        is_chosen: false,
    });
    let asked = Asked::one("setup:open", said(lang, "setup_select_placeholder"));
    let menu = Component::menu(Menu::of_choices(asked, choices.collect()));

    let next = steps.iter().find(|step| !step.done);
    let mut buttons: Vec<Button> = next.map(|next| to_next(lang, next)).into_iter().collect();
    buttons.extend(on_dashboard(
        guild_id,
        "/setup",
        said(lang, "setup_btn_guide"),
    ));
    let embed = Embed {
        title: said(lang, "setup_home_title"),
        color: if done == total { SUCCESS } else { PRIMARY },
        description: Some(lines.join("\n")),
        ..Embed::default()
    };
    Ok(Message::embed(embed).with_components(with_buttons(vec![menu], buttons)))
}

/// One step. `notice`: what was just done there.
async fn step(
    call: &Call,
    guild_id: &str,
    key: &str,
    notice: Option<&str>,
) -> Result<Message, Failed> {
    let (lang, db) = (call.lang, &call.engine.db);
    let Some(progress) = Progress::read(db, guild_id).await? else {
        return Ok(unknown_server(lang));
    };
    let steps = to_set(&progress);
    let Some(place) = steps.iter().position(|step| step.key == key) else {
        return home(call, guild_id).await;
    };
    let step = &steps[place];
    let chosen = Chosen::read(db, guild_id).await?;

    let mut lines = Vec::new();
    if let Some(notice) = notice {
        lines.extend([format!("> {notice}"), String::new()]);
    }
    let state = if step.done {
        "setup_status_done"
    } else {
        "setup_status_todo"
    };
    let current = chosen.shown(key).map(|current| format!(" · {current}"));
    lines.extend([
        of_step(lang, key, "why"),
        String::new(),
        format!("{}{}", said(lang, state), current.unwrap_or_default()),
    ]);
    if let Some(detail) = step
        .detail
        .as_ref()
        .filter(|_| !step.done && key == "tickets")
    {
        lines.push(said_with(
            lang,
            "setup_status_missing",
            &[("detail", detail)],
        ));
    }

    let mut rows = controls(lang, key, &chosen);
    if key == SECURITY {
        lines.push(String::new());
        lines.extend(security::state(call, guild_id).await?);
        if !step.done {
            let label = said(lang, "setup_protection_enable");
            let button = Button::new(Style::Success, "setup:act:protection", label);
            rows.push(Component::buttons(vec![button]));
        }
        rows.extend(security::tools(lang));
    } else if rows.is_empty() {
        lines.extend([String::new(), said(lang, "setup_dashboard_only")]);
    }

    let back = Button::new(Style::Secondary, "setup:home", said(lang, "setup_btn_back"));
    let mut buttons = vec![back.with_emoji("⬅️")];
    // The next to do after this one, from the first again at the end.
    let mut others = steps[place + 1..].iter().chain(&steps[..place]);
    buttons.extend(
        others
            .find(|step| !step.done)
            .map(|next| to_next(lang, next)),
    );
    let label = said(lang, "setup_btn_dashboard");
    buttons.extend(on_dashboard(guild_id, step.href, label));
    let embed = Embed {
        title: format!("{} {}", emoji_of(key), of_step(lang, key, "label")),
        color: if step.done { SUCCESS } else { PRIMARY },
        description: Some(lines.join("\n")),
        ..Embed::default()
    };
    Ok(Message::embed(embed).with_components(with_buttons(rows, buttons)))
}

/// What sets the step here. Nothing when only the dashboard does.
fn controls(lang: Lang, key: &str, chosen: &Chosen) -> Vec<Component> {
    let asked = |kind: &str| {
        let placeholder = said(lang, &format!("setup_pick_{kind}"));
        Asked::one(format!("setup:set:{key}"), placeholder)
    };
    let menu = match key {
        "logs" | "sanction-alerts" | "welcome" => {
            Menu::of_text_channels(asked("channel"), chosen.identifier(key))
        }
        "moderator-role" => Menu::of_roles(asked("role"), chosen.identifier(key)),
        "timezone" => {
            let current = chosen.timezone.as_str();
            let own = (!current.is_empty() && !TIMEZONES.contains(&current)).then_some(current);
            let zones = own.into_iter().chain(TIMEZONES).take(MOST_CHOICES);
            let choices = zones.map(|zone| Choice {
                label: zone.to_owned(),
                value: zone.to_owned(),
                is_chosen: zone == current,
                ..Choice::default()
            });
            Menu::of_choices(asked("timezone"), choices.collect())
        }
        TICKET_QUOTAS => {
            let (style, label) = if chosen.has_ticket_quotas {
                (Style::Secondary, "setup_quota_off")
            } else {
                (Style::Success, "setup_quota_on")
            };
            let button = Button::new(style, "setup:act:ticket-quotas", said(lang, label));
            return vec![Component::buttons(vec![button])];
        }
        _ => return Vec::new(),
    };
    vec![Component::menu(menu)]
}

fn with_buttons(mut rows: Vec<Component>, buttons: Vec<Button>) -> Vec<Component> {
    if !buttons.is_empty() {
        rows.push(Component::buttons(buttons));
    }
    rows
}

fn to_next(lang: Lang, next: &Step) -> Button {
    let id = format!("setup:step:{}", next.key);
    Button::new(Style::Primary, id, said(lang, "setup_btn_next")).with_emoji("➡️")
}

fn on_dashboard(guild_id: &str, path: &str, label: String) -> Option<Button> {
    let origin = SETTINGS.dashboard_url.trim_end_matches('/');
    let url = format!("{origin}{path}?guild={guild_id}");
    (!origin.is_empty()).then(|| Button::link(url, label))
}

fn bar(done: usize, total: usize) -> String {
    const SIZE: usize = 10;
    let filled = (done as f64 / total.max(1) as f64 * SIZE as f64).round() as usize;
    format!("{}{}", "▰".repeat(filled), "▱".repeat(SIZE - filled))
}

fn clipped(text: &str) -> String {
    if length(text) <= LONGEST_CHOICE {
        return text.to_owned();
    }
    format!("{}…", cut_text(text, LONGEST_CHOICE - 1))
}
