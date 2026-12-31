//! The commands of the levels: `/rank`, `/leveling`, `/leaderboard` and `/top`.
pub mod leaderboard;
pub mod rank;
pub mod staff;
pub mod standing;
pub mod top;

use runique::translation::Lang;

use base_bot::told::leveling::DrawnCurve;
use base_discord::{
    requests::{
        attached_files::AttachedFile,
        messages::{Message, components::Component},
    },
    server_content::emojis::Emojis,
};
use discord_shared::{checks::failures::Failed, language::said, sending::calls::CommandCall};
use guild_progression::levels::Curve;

/// How much XP each level asks, as the drawings take it.
pub fn drawn_curve(curve: &Curve) -> DrawnCurve {
    DrawnCurve {
        base_xp: curve.base_xp,
        linear_xp: curve.linear_xp,
        exponent: curve.exponent,
        max_level: curve.max_level,
    }
}

/// `text` behind the emoji `sign`: `:error:`, `:success:`.
async fn signed(sign: &str, text: &str) -> Message {
    let sign = Emojis::of_discord().await.draw(sign);
    Message::text(format!("{sign} {text}"))
}

/// Says, under the name `text`, that the command is for servers.
async fn refuse_outside_servers(call: &CommandCall, text: &str) -> Result<(), Failed> {
    let refusal = signed(":error:", &said(call.lang, text)).await;
    call.answer_privately(&refusal).await
}

/// Why it failed, as the member is told: the text `usual` when nothing precise can be said.
fn reason_of(lang: Lang, failure: &Failed, usual: &str) -> String {
    failure.told_or(|| said(lang, usual))
}

/// A container that shows the picture named `name`, above `parts`.
fn shown_picture(name: &str, content: Vec<u8>, color: u32, parts: Vec<Component>) -> Message {
    let mut all = vec![Component::gallery([format!("attachment://{name}")])];
    all.extend(parts);
    Message {
        files: vec![AttachedFile {
            name: name.to_string(),
            content: content.into(),
        }],
        ..Message::components(vec![Component::container(Some(color), all)])
    }
}
