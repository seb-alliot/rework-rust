//! `/suggest`, and the form it opens without a text, as the button of the channel does.
use runique::chrono::DateTime;
use runique::prelude::tracing;

use super::{FORM, SUGGESTIONS};
use base_discord::{
    Refusal,
    requests::{
        interactions::Suggestion,
        messages::{Message, menus::Choice},
    },
};
use discord_shared::{
    calls::{Call, CommandCall, ComponentCall, FormCall},
    failures::Failed,
    forms::{Form, MenuField, TextField},
    language::{said, said_with},
    servers,
};
use guild_suggestions::creation::{self, Author, Idea, NotCreated};

const TITLE: &str = "suggestion_title";
const CATEGORY: &str = "suggestion_category";
const CONTENT: &str = "suggestion_content";

const LONGEST_TITLE: u16 = creation::LONGEST_TITLE as u16;
const SHORTEST_CONTENT: u16 = 10;
const LONGEST_CONTENT: u16 = 1000;
/// Discord refuses a longer menu.
const MOST_CHOICES: usize = 25;

/// Said in French whatever the language of the server, as the TypeScript bot does.
const OFF: &str = "Le système de suggestions est désactivé sur ce serveur.";

pub async fn from_command(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return refuse_outside(call).await;
    };
    let content = call.text("suggestion");
    let Some(content) = content.filter(|content| !content.trim().is_empty()) else {
        return open_form(call).await;
    };
    call.answer_later_privately().await?;
    let idea = Idea {
        title: call.text("title"),
        category: call.text("category"),
        content,
    };
    propose(call, guild_id, &idea).await
}

/// The categories of the server that hold what is typed.
pub async fn complete(call: &CommandCall) -> Result<(), Failed> {
    let typed = call.typed().map_or("", |(_, typed)| typed).to_lowercase();
    let matching = categories(call).await?.into_iter();
    let matching = matching.filter(|name| name.to_lowercase().contains(&typed));
    let suggestions: Vec<Suggestion> = matching
        .map(|name| Suggestion {
            value: name.clone(),
            name,
        })
        .collect();
    call.suggest(&suggestions).await
}

pub async fn from_button(call: &ComponentCall) -> Result<(), Failed> {
    open_form(call).await
}

pub async fn from_form(call: &FormCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return refuse_outside(call).await;
    };
    call.answer_later_privately().await?;
    let chosen = call.chosen(CATEGORY).unwrap_or_default();
    let idea = Idea {
        title: call.text(TITLE),
        category: chosen.first().map(String::as_str),
        content: call.text(CONTENT).unwrap_or_default(),
    };
    propose(call, guild_id, &idea).await
}

async fn refuse_outside(call: &Call) -> Result<(), Failed> {
    let refusal = said(call.lang, "b5_guild_only");
    call.answer_privately(&Message::text(refusal)).await
}

async fn categories(call: &Call) -> Result<Vec<String>, Failed> {
    Ok(match &call.guild_id {
        Some(guild_id) => creation::categories(&call.engine.db, guild_id).await?,
        None => Vec::new(),
    })
}

/// The category is only asked for where the server has some.
async fn open_form(call: &Call) -> Result<(), Failed> {
    let word = |key: &str| said(call.lang, &format!("b5_suggest_modal_{key}"));
    let title = TextField::line(TITLE)
        .hint(word("title_ph"))
        .optional()
        .at_most(LONGEST_TITLE);
    let content = TextField::paragraph(CONTENT)
        .hint(word("content_ph"))
        .at_least(SHORTEST_CONTENT)
        .at_most(LONGEST_CONTENT);
    let mut form = Form::new(FORM, word("title")).with(word("title_label"), title);
    let choices: Vec<Choice> = categories(call)
        .await?
        .into_iter()
        .take(MOST_CHOICES)
        .map(|name| Choice {
            label: name.clone(),
            value: name,
            ..Choice::default()
        })
        .collect();
    if !choices.is_empty() {
        let menu = MenuField::of_choices(CATEGORY, choices)
            .hint(word("category_ph"))
            .optional();
        form = form.with(word("category_label"), menu);
    }
    call.open_form(&form.with(word("content_label"), content))
        .await
}

/// Creates the suggestion, and tells its author what became of it.
async fn propose(call: &Call, guild_id: &str, idea: &Idea<'_>) -> Result<(), Failed> {
    let told = match create(call, guild_id, idea).await {
        Ok(id) => said_with(call.lang, "b5_suggest_success", &[("id", &id)]),
        Err(failure) => {
            let why = in_words(failure);
            said_with(call.lang, "b5_suggest_error", &[("error", &why)])
        }
    };
    call.edit_answer(&Message::text(told)).await
}

/// The button and the form aren't refused with the module: it is checked here, the plan of
/// the server included.
async fn create(call: &Call, guild_id: &str, idea: &Idea<'_>) -> Result<String, NotCreated> {
    if !servers::runs(&call.engine, guild_id, SUGGESTIONS).await? {
        return Err(NotCreated::Refused(OFF.to_string()));
    }
    let joined_at = call.member.as_ref().and_then(|member| member.joined_at);
    let joined_at = joined_at.and_then(|at| DateTime::from_timestamp_micros(at.as_micros()));
    let author = Author {
        user_id: &call.user_id,
        username: &call.user.name,
        role_ids: &call.role_ids,
        manages_server: call.is_privileged,
        joined_at: joined_at.map(|at| at.naive_utc()),
    };
    creation::create(&call.engine, guild_id, call.lang, &author, idea).await
}

fn in_words(failure: NotCreated) -> String {
    let failure = match failure {
        NotCreated::Refused(why) => return why,
        NotCreated::Discord(error) => Failed::from(Refusal::from(error)),
        NotCreated::Database(error) => Failed::from(error),
    };
    tracing::error!(%failure, "suggestion non créée");
    failure.told().to_string()
}
