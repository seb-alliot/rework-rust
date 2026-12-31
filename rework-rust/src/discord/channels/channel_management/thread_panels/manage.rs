//! « Gérer » : what the member can do with the thread, as `/thread manage` shows it too.
use super::{
    ACT, CLAIM, Here,
    actions::{Action, claiming::is_claimable},
    either,
};
use crate::auto_threads::server_with;
use base_discord::{
    Refusal,
    requests::messages::{
        Message,
        components::{Button, Component, Style},
        menus::{Asked, Choice, Menu},
    },
    server_content::{emojis::PartialEmoji, server::kind},
};
use base_writing::format::mentions;
use discord_shared::{checks::failures::Failed, sending::calls::ComponentCall};
use guild_channels::threads::thread_panels::{
    applied::{AppliedPanel, PanelButton},
    on_discord,
};

pub async fn show(call: &ComponentCall) -> Result<(), Failed> {
    let Some(here) = Here::or_tell(call, false).await? else {
        return Ok(());
    };
    show_here(&here).await
}

/// In a new answer that only the member sees.
pub async fn show_here(here: &Here<'_>) -> Result<(), Failed> {
    here.call.answer_later_privately().await?;
    here.call.edit_answer(&menu(here).await?).await
}

pub async fn menu(here: &Here<'_>) -> Result<Message, Failed> {
    let call = here.call;
    let lang = call.lang;
    let record = &here.record;
    let panel = AppliedPanel::find(&call.engine.db, here.guild_id, &record.panel_id).await?;
    let button = panel
        .as_ref()
        .and_then(|panel| panel.button(&record.button_id));
    let actions = available(here, button).await?;
    let is_claimable = !here.is_owner() && is_claimable(here, button).await;

    let owner_id = &record.owner_id;
    let mut lines = vec![either(
        lang,
        format!("👑 Propriétaire : <@{owner_id}>"),
        format!("👑 Owner: <@{owner_id}>"),
    )];
    if !here.trusted().is_empty() {
        let trusted = mentions(here.trusted());
        lines.push(either(
            lang,
            format!("🤝 Confiance : {trusted}"),
            format!("🤝 Trusted: {trusted}"),
        ));
    }
    if !here.banned().is_empty() {
        let count = here.banned().len();
        lines.push(either(
            lang,
            format!("🚫 Bannis : {count}"),
            format!("🚫 Banned: {count}"),
        ));
    }

    let mut components = Vec::new();
    if !actions.is_empty() {
        let choices = actions.into_iter().map(|action| Choice {
            label: action.label(lang),
            value: action.name().to_string(),
            emoji: PartialEmoji::written(action.emoji()),
            ..Choice::default()
        });
        let asked = Asked::one(
            ACT,
            either(lang, "Que veux-tu faire ?", "What do you want to do?"),
        );
        components.push(Component::menu(Menu::of_choices(asked, choices.collect())));
    } else if is_claimable {
        lines.push(either(
            lang,
            "Le propriétaire n’est plus là : tu peux réclamer ce fil.",
            "The owner is gone: you can claim this thread.",
        ));
    } else {
        lines.push(either(
            lang,
            "Seuls le propriétaire, ses membres de confiance et les modérateurs gèrent ce fil.",
            "Only the owner, their trusted members and moderators manage this thread.",
        ));
    }
    if is_claimable {
        let claim = Button::new(Style::Primary, CLAIM, Action::Claim.label(lang));
        let claim = claim.with_emoji(Action::Claim.emoji());
        components.push(Component::buttons(vec![claim]));
    }
    Ok(Message::text(lines.join("\n")).with_components(components))
}

/// What the menu offers, as the thread is now. Claiming has a button of its own.
async fn available(here: &Here<'_>, button: Option<&PanelButton>) -> Result<Vec<Action>, Failed> {
    let allowed = Action::ALL.into_iter();
    let allowed = allowed.filter(|action| *action != Action::Claim && here.allows(*action));
    let mut actions: Vec<Action> = allowed.collect();
    if actions.is_empty() {
        return Ok(actions);
    }
    let thread = on_discord::read(here.thread_id).await;
    let thread = thread.map_err(Refusal::from)?;
    let is_archived = thread.as_ref().is_some_and(|thread| thread.is_archived());
    let is_locked = thread.as_ref().is_some_and(|thread| thread.is_locked());
    let parent_id = &here.record.parent_id;
    let server = server_with(here.guild_id, parent_id).await;
    let server = server.map_err(Refusal::from)?;
    let parent = (*server)
        .as_ref()
        .and_then(|server| server.channel(parent_id));
    let is_forum = parent.is_some_and(|parent| matches!(parent.kind, kind::FORUM | kind::MEDIA));
    let button = button.filter(|_| is_forum);
    actions.retain(|action| match action {
        Action::Close => !is_archived,
        Action::Reopen => is_archived,
        Action::Lock => !is_locked,
        Action::Unlock => is_locked,
        Action::Tags => button.is_some_and(|button| !button.forum_choice_tag_ids.is_empty()),
        Action::Resolve => button.is_some_and(|button| button.resolved_tag_id.is_some()),
        Action::Unban => !here.banned().is_empty(),
        Action::Untrust => !here.trusted().is_empty(),
        _ => true,
    });
    Ok(actions)
}
