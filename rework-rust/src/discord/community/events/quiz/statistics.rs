//! How the answers to a quiz are spread, for who asks from its results.
use runique::prelude::*;

use crate::{RESULT_PAGE, STATISTICS, after, event_of};
use base_discord::requests::messages::{
    Message,
    components::{Button, Component, Style},
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::ComponentCall,
};
use guild_events::{
    on_discord::{RUNNING, embed, shortened},
    public_quiz::label,
    statistics::quiz::{Quiz, of_quiz},
};

const LONGEST_QUESTION: usize = 200;
/// The name of a field.
const LONGEST_OPTION: usize = 256;
/// What an embed takes, the total aside.
const MOST_OPTIONS: usize = 24;

pub async fn show(call: &ComponentCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let event_id = after(&call.custom_id, STATISTICS);
    let db = &call.engine.db;
    let shown = match event_of(db, guild_id, event_id).await? {
        Some(event) => of_quiz(db, &event.id).await?,
        None => None,
    };
    let message = match shown {
        Some(quiz) => spread(call, event_id, &quiz),
        None => Message::text(said(call.lang, "x2_ih_event_no_stats")),
    };
    call.edit_answer(&message).await
}

fn spread(call: &ComponentCall, event_id: &str, quiz: &Quiz) -> Message {
    let lang = call.lang;
    let question = shortened(&quiz.question_text, LONGEST_QUESTION);
    let told = if question.is_empty() {
        said(lang, "x2_ih_event_distribution")
    } else {
        question
    };
    let mut shown = embed(&said(lang, "x2_ih_event_stats_title"), Some(told), RUNNING);
    // The places are texts: they come in the order of texts.
    let mut counts: Vec<(usize, u64)> = quiz
        .distribution
        .iter()
        .filter_map(|(place, count)| Some((place.parse().ok()?, *count)))
        .collect();
    counts.sort_unstable();
    for (place, count) in counts.iter().take(MOST_OPTIONS) {
        let option = quiz.options.get(place).map(label).unwrap_or_default();
        let name = if option.is_empty() {
            said_with(
                lang,
                "x2_ih_event_option",
                &[("n", &(place + 1).to_string())],
            )
        } else {
            shortened(option, LONGEST_OPTION)
        };
        let votes = said_with(lang, "x2_ih_event_votes", &[("count", &count.to_string())]);
        shown.fields.push((name, votes, true));
    }
    let total: u64 = counts.iter().map(|(_, count)| count).sum();
    let named = said(lang, "x2_ih_event_total");
    shown.fields.push((named, total.to_string(), true));
    let details = Button::new(
        Style::Secondary,
        format!("{RESULT_PAGE}{event_id}:0"),
        said(lang, "x2_ih_event_details"),
    );
    Message::embed(shown).with_components(vec![Component::buttons(vec![details])])
}
