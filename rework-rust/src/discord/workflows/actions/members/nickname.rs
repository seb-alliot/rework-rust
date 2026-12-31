//! Naming a member on the server.
use super::{input, target};
use crate::{
    effects::{Around, Refused},
    listening::echoes::expect_nickname,
};
use base_discord::members::nickname_and_voice::rename;
use base_writing::sent_values::cut_text;
use guild_workflows::{effects::Inputs, values::as_text};

const LONGEST_NICKNAME: usize = 32;
/// Shown in the journal of the server.
const REASON: &str = "Workflow";

/// An empty name gives the member back the one of their account.
// Bot: told of an echo even when the name stayed the same. Discord sends nothing back then,
// and the next person to give that name was taken for the bot for thirty seconds.
pub(super) async fn change(around: &Around<'_>, inputs: &Inputs) -> Result<(), Refused> {
    let member = target(around, inputs).await?;
    let written = as_text(input(inputs, "nickname"));
    let nickname = Some(cut_text(&written, LONGEST_NICKNAME)).filter(|name| !name.is_empty());

    let (here, user_id) = (around.here, member.id());
    // Discord keeps a name without the spaces around it.
    let kept = nickname.unwrap_or_default().trim();
    let changes = member.nick.as_deref().unwrap_or_default() != kept;
    let expected = changes.then(|| expect_nickname(here, user_id, nickname));
    let renamed = rename(here, user_id, nickname, REASON).await;
    renamed.map_err(|error| {
        if let Some(expected) = expected {
            expected.forget();
        }
        Refused::of("Changer le surnom", error)
    })
}
