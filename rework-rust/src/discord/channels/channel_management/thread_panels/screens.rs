//! What is asked next for the action chosen in the menu « Gérer ».
use runique::prelude::tracing;

use super::{
    Here, MEMBERS_OF, MOST_TAGS, TEXT_OF, VALUE, VALUES_OF, act,
    actions::{Action, Outcome},
    either, is_private, manage,
    opening::{MOST_CHOICES, duration},
    told,
};
use crate::auto_threads::server_with;
use base_discord::{
    Refusal,
    requests::{
        a_few_at_once,
        messages::{
            Message,
            components::Component,
            menus::{Asked, Choice, Menu},
        },
    },
    server_content::server::{self, kind},
};
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    screens::forms::{Form, TextField},
    sending::calls::ComponentCall,
};
use guild_channels::threads::thread_panels::{SLOWMODE_SECONDS, applied::AppliedPanel, on_discord};

const LONGEST_LABEL: usize = 100;
const MOST_MEMBERS: u8 = 10;
/// How many names are asked of Discord together.
const AT_ONCE: usize = 5;

pub async fn choose(call: &ComponentCall) -> Result<(), Failed> {
    let is_over = is_private(call);
    let Some(here) = Here::or_tell(call, is_over).await? else {
        return Ok(());
    };
    let chosen = call.values.first();
    let Some(action) = chosen.and_then(|name| Action::named(name)) else {
        return Ok(());
    };
    match action {
        Action::Rename | Action::Pin => ask_text(&here, action).await,
        Action::Slowmode => ask_delay(&here).await,
        Action::Tags => ask_tags(&here).await,
        Action::Unban | Action::Untrust => ask_among(&here, action).await,
        Action::Add | Action::Remove | Action::Ban | Action::Trust | Action::Transfer => {
            ask_members(&here, action).await
        }
        Action::Close
        | Action::Reopen
        | Action::Lock
        | Action::Unlock
        | Action::Resolve
        | Action::Claim => act(&here, is_over, action, &[]).await,
    }
}

async fn ask_text(here: &Here<'_>, action: Action) -> Result<(), Failed> {
    let call = here.call;
    let lang = call.lang;
    let form = Form::new(format!("{TEXT_OF}{}", action.name()), action.label(lang));
    let field = TextField::line(VALUE);
    let form = if action == Action::Rename {
        let field = field.at_most(100);
        // Only a help: the form opens without it.
        let field = match on_discord::read(here.thread_id).await {
            Ok(Some(thread)) => field.holding(thread.name),
            Ok(None) => field,
            Err(error) => {
                let thread_id = here.thread_id;
                tracing::warn!(%error, thread_id, "nom du fil illisible");
                field
            }
        };
        form.with(either(lang, "Nouveau nom", "New name"), field)
    } else {
        let label = either(lang, "Lien ou identifiant du message", "Message link or ID");
        let hint = "https://discord.com/channels/…";
        form.with(label, field.at_most(200).hint(hint))
    };
    call.open_form(&form).await
}

/// A question over the menu, with what answers it.
fn screen(question: String, menu: Menu) -> Message {
    Message::text(question).with_components(vec![Component::menu(menu)])
}

fn asked(prefix: &str, action: Action, least: u8, most: u8) -> Asked {
    Asked {
        custom_id: format!("{prefix}{}", action.name()),
        placeholder: None,
        least,
        most,
        disabled: false,
    }
}

async fn ask_delay(here: &Here<'_>) -> Result<(), Failed> {
    let call = here.call;
    let lang = call.lang;
    call.update_later().await?;
    let thread = on_discord::read(here.thread_id).await;
    let thread = thread.map_err(Refusal::from)?;
    let now = thread.map_or(0, |thread| thread.rate_limit_per_user.unwrap_or(0));
    let choices = SLOWMODE_SECONDS.iter().map(|&seconds| Choice {
        label: if seconds == 0 {
            either(lang, "Désactivé", "Off")
        } else {
            duration(lang, seconds)
        },
        value: seconds.to_string(),
        is_chosen: seconds == now,
        ..Choice::default()
    });
    let question = either(
        lang,
        "Délai entre deux messages :",
        "Delay between two messages:",
    );
    let menu = Menu::of_choices(asked(VALUES_OF, Action::Slowmode, 1, 1), choices.collect());
    call.edit_answer(&screen(question, menu)).await
}

async fn ask_tags(here: &Here<'_>) -> Result<(), Failed> {
    let call = here.call;
    let lang = call.lang;
    call.update_later().await?;
    let (choices, most) = tags_to_choose(here).await?;
    if most == 0 {
        let none = Outcome::refused(either(
            lang,
            "Aucun tag à choisir pour ce post.",
            "No tag to pick for this post.",
        ));
        return call.edit_answer(&told(&none)).await;
    }
    let question = either(lang, "Tags du post :", "Post tags:");
    let menu = Menu::of_choices(asked(VALUES_OF, Action::Tags, 0, most), choices);
    call.edit_answer(&screen(question, menu)).await
}

/// The tags offered, and how many the post has room for beside those nobody chooses.
async fn tags_to_choose(here: &Here<'_>) -> Result<(Vec<Choice>, u8), Failed> {
    let none = (Vec::new(), 0);
    let record = &here.record;
    let db = &here.call.engine.db;
    let panel = AppliedPanel::find(db, here.guild_id, &record.panel_id).await?;
    let button = panel
        .as_ref()
        .and_then(|panel| panel.button(&record.button_id));
    let server = server_with(here.guild_id, &record.parent_id).await;
    let server = server.map_err(Refusal::from)?;
    let parent = (*server)
        .as_ref()
        .and_then(|server| server.channel(&record.parent_id))
        .filter(|parent| matches!(parent.kind, kind::FORUM | kind::MEDIA));
    let thread = on_discord::read(here.thread_id).await;
    let thread = thread.map_err(Refusal::from)?;
    let (Some(button), Some(parent), Some(thread)) = (button, parent, thread) else {
        return Ok(none);
    };
    let offered = &button.forum_choice_tag_ids;
    let applied = &thread.applied_tags;
    let tags = parent.available_tags.iter();
    let tags = tags.filter(|tag| offered.contains(&tag.id));
    let choices: Vec<Choice> = tags
        .take(MOST_CHOICES)
        .map(|tag| Choice {
            label: tag.name.clone(),
            value: tag.id.clone(),
            is_chosen: applied.contains(&tag.id),
            ..Choice::default()
        })
        .collect();
    let kept = applied.iter().filter(|id| !offered.contains(id)).count();
    let most = choices.len().min(MOST_TAGS.saturating_sub(kept));
    Ok((choices, u8::try_from(most).unwrap_or(0)))
}

/// Among those banned, or trusted: some may have left the server.
async fn ask_among(here: &Here<'_>, action: Action) -> Result<(), Failed> {
    let call = here.call;
    call.update_later().await?;
    let ids = if action == Action::Unban {
        here.banned()
    } else {
        here.trusted()
    };
    let ids = &ids[..ids.len().min(MOST_CHOICES)];
    // Somebody took the last one out since the menu was shown.
    if ids.is_empty() {
        return call.edit_answer(&manage::menu(here).await?).await;
    }
    let asked_names = ids.iter().map(|id| {
        let (guild_id, id) = (here.guild_id.to_string(), id.clone());
        async move {
            let member = server::member(&guild_id, &id).await.ok();
            let member = member.as_deref().and_then(Option::as_ref);
            let name = member.map(|member| member.shown_name().to_string());
            (id, name)
        }
    });
    let names = a_few_at_once(AT_ONCE, asked_names.collect()).await;
    let choices = ids.iter().map(|id| {
        let named = names.iter().find(|(named, _)| named == id);
        let name = named.and_then(|(_, name)| name.as_ref()).unwrap_or(id);
        Choice {
            label: cut_text(name, LONGEST_LABEL).to_string(),
            value: id.clone(),
            ..Choice::default()
        }
    });
    let most = u8::try_from(ids.len()).unwrap_or(1);
    let menu = Menu::of_choices(asked(VALUES_OF, action, 1, most), choices.collect());
    call.edit_answer(&screen(pick_members(here), menu)).await
}

async fn ask_members(here: &Here<'_>, action: Action) -> Result<(), Failed> {
    let (question, most) = if action == Action::Transfer {
        let question = either(
            here.call.lang,
            "À qui confier le fil ?",
            "Who should own the thread?",
        );
        (question, 1)
    } else {
        (pick_members(here), MOST_MEMBERS)
    };
    let menu = Menu::of_members(asked(MEMBERS_OF, action, 1, most));
    here.call.update(screen(question, menu)).await
}

fn pick_members(here: &Here<'_>) -> String {
    either(here.call.lang, "Choisis les membres :", "Pick the members:")
}
