//! What a click may change, at one instant, in plain words.
use runique::prelude::tracing;

use discord_shared::{
    language::{said, said_with},
    voices::voice,
};
use guild_temp_voice::{acting::StaffRight, own_settings::not_asked_about};

use super::choice;
use crate::{
    channel::OnDiscord,
    clicks::{asked::Asked, click::Click},
    panel::state::State,
    texts::panel,
};

/// Name and value, in the order they are shown.
pub type Photo = Vec<(String, String)>;

/// Read on Discord; `None` when it can't be.
pub async fn take(click: &Click<'_>, asked: &Asked<'_>) -> Option<Photo> {
    let (around, open) = (&click.around, click.open_now());
    let channel = OnDiscord::read_alone(&around.guild_id, &click.channel_id).await;
    let channel = channel.inspect_err(|error| {
        let channel_id = &click.channel_id;
        tracing::debug!(%error, channel_id, "état du salon vocal illisible pour le journal");
    });
    let channel = channel.ok()?;
    let state = State::read(around, &channel, &open).await;
    let lang = around.lang;
    let named = |name: &str| said(lang, &format!("log_tempvoice_state_{name}"));
    let value = |name: &str| said(lang, &format!("log_tempvoice_val_{name}"));

    let name = Some(channel.name.clone()).filter(|name| !name.is_empty());
    let seats = match state.seats {
        0 => value("unlimited"),
        seats => seats.to_string(),
    };
    let lock = if state.is_locked { "locked" } else { "open" };
    let role = state.reserved_for.map(|id| format!("<@&{id}>"));
    let mut photo = vec![
        (named("name"), name.unwrap_or_else(|| value("none"))),
        (named("limit"), seats),
        (named("mode"), state.write_mode.label(lang)),
        (named("lock"), value(lock)),
        (
            panel(lang, "field_visibility"),
            state.visibility.label(lang),
        ),
        (named("reserved"), role.unwrap_or_else(|| value("none"))),
        (named("owner"), format!("<@{}>", state.owner_id)),
    ];
    if asked.action == "reglages_mod" {
        let rights = StaffRight::ALL.iter().copied();
        let given = rights.filter(|right| !click.settings.staff_rights.are_for_admins(*right));
        let given = Some(choice::titles(given, lang)).filter(|given| !given.is_empty());
        photo.push((named("mods"), given.unwrap_or_else(|| value("none"))));
    }
    if let Some(member_id) = choice::target(asked) {
        photo.extend(of_member(click, asked, &channel, member_id).await);
    }
    Some(photo)
}

async fn of_member(
    click: &Click<'_>,
    asked: &Asked<'_>,
    channel: &OnDiscord,
    member_id: &str,
) -> Photo {
    let (around, open) = (&click.around, click.open_now());
    let (lang, guild_id) = (around.lang, around.guild_id.as_str());
    let mention = format!("<@{member_id}>");
    let line = |name: &str, value: &str| {
        let name = format!("log_tempvoice_state_{name}");
        let value = said(lang, &format!("log_tempvoice_val_{value}"));
        (said_with(lang, &name, &[("target", &mention)]), value)
    };
    let yes_no = |is_so: bool| if is_so { "yes" } else { "no" };

    // Discord may not have told yet that they were taken out.
    let is_out = click.outcome.taken_out.iter().any(|id| id == member_id);
    let place = voice::place_of(guild_id, member_id);
    let is_present = !is_out && place.as_deref() == Some(channel.id.as_str());
    let writes = match open.write_exceptions.get(member_id) {
        Some(true) => "chat_allow",
        Some(false) => "chat_deny",
        None => "chat_follow",
    };
    let mut lines = vec![
        line("present", yes_no(is_present)),
        line("allowed", yes_no(channel.is_trusted(member_id))),
        line("banned", yes_no(channel.is_banned(member_id))),
        line("chat", writes),
    ];
    if asked.is_write_question() || asked.action == "m_redemander" {
        let silenced = not_asked_about(around.db(), guild_id, &open.owner_id).await;
        let is_asked = !silenced.iter().any(|id| id == member_id);
        lines.push(line("chat_ask", yes_no(is_asked)));
    }
    lines
}

/// The lines that changed, before then after; `None` when none did. Both are of the same
/// click: their lines are the same, in the same order.
pub fn changes(before: Photo, after: Photo) -> Option<(String, String)> {
    let mut told = (Vec::new(), Vec::new());
    for ((name, former), (_, new)) in before.into_iter().zip(after) {
        if former != new {
            told.0.push(format!("**{name}** — {former}"));
            told.1.push(format!("**{name}** — {new}"));
        }
    }
    (!told.0.is_empty()).then(|| (told.0.join("\n"), told.1.join("\n")))
}
