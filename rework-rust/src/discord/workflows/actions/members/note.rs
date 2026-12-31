//! Adding a line to what the moderators keep in writing about a member.
use super::{input, target};
use crate::effects::{Around, Refused};
use guild_members::member_file::moderator_note::{LONGEST_NOTE, add_line, automatic_line};
use guild_workflows::{effects::Inputs, values::as_text};

const LONGEST_LINE: usize = 300;

pub(super) async fn add(around: &Around<'_>, inputs: &Inputs) -> Result<(), Refused> {
    const ACTION: &str = "Ajouter une note au membre";

    let member = target(around, inputs).await?;
    // On one line: a second one would never be taken away with the first.
    let written = as_text(input(inputs, "text"));
    let words: Vec<&str> = written.split_whitespace().collect();
    let text: String = words.join(" ").chars().take(LONGEST_LINE).collect();
    if text.is_empty() {
        return Err(Refused::of(ACTION, "la note est vide"));
    }
    let line = automatic_line(&text);
    if add_line(&around.engine.db, around.here, member.id(), &line).await? {
        return Ok(());
    }
    let why = format!(
        "la note de {} est pleine ({LONGEST_NOTE} caractères) et ne contient aucune ligne automatique à retirer",
        member.user.tag()
    );
    Err(Refused::of(ACTION, why))
}
