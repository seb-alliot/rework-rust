//! The commands of the statistics: `/serverstats`, `/stats`, `/invites`, `/widget` and
//! `/pulse`.
pub mod invites;
pub mod member_stats;
pub mod pulse;
pub mod server_stats;
mod server_tops;
pub mod widget;

use runique::{
    chrono::{TimeDelta, Utc},
    prelude::tracing,
};
use twilight_model::user::User;

use base_discord::{
    requests::{
        attached_files::AttachedFile,
        messages::{Message, components::Component},
    },
    server_content::emojis::Emojis,
};
use base_discord_people::identities::{IMAGES, image_format, usual_avatar};
use discord_shared::{calls::CommandCall, failures::Failed, language::said, panels::PRIMARY};

const USUAL_DAYS: i64 = 30;

/// The days asked for: 7, 30 or 90, Discord takes nothing else.
fn days_asked(call: &CommandCall) -> i64 {
    call.integer("periode").unwrap_or(USUAL_DAYS)
}

/// The key of the first of the last `days` days, today included, as the statistics are
/// kept: in UTC.
fn first_day(days: i64) -> String {
    let day = Utc::now().date_naive() - TimeDelta::days(days - 1);
    day.format("%Y-%m-%d").to_string()
}

/// Says, under the name `text`, that the command is for servers.
async fn refuse_outside_servers(call: &CommandCall, text: &str) -> Result<(), Failed> {
    let cross = Emojis::of_discord().await.draw(":error:");
    let message = Message::text(format!("{cross} {}", said(call.lang, text)));
    call.answer_privately(&message).await
}

/// A picture named `name`, above a line of text.
fn shown_picture(name: &str, content: Vec<u8>, text: String) -> Message {
    let parts = vec![
        Component::gallery([format!("attachment://{name}")]),
        Component::text(text),
    ];
    Message {
        files: vec![AttachedFile {
            name: name.to_string(),
            content,
        }],
        ..Message::components(vec![Component::container(Some(PRIMARY), parts)])
    }
}

fn not_drawn(error: &str) -> Failed {
    tracing::error!(error, "image de statistiques non dessinée");
    Failed::Undelivered("image de statistiques non dessinée")
}

/// The picture of the account, not the one chosen for the server.
fn picture_of(user: &User) -> String {
    let user_id = user.id.to_string();
    let Some(hash) = &user.avatar else {
        return usual_avatar(&user_id);
    };
    let hash = hash.to_string();
    let kind = image_format(&hash);
    format!("{IMAGES}/avatars/{user_id}/{hash}.{kind}")
}
