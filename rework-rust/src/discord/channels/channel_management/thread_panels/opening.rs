//! A button of a panel: the form that asks what the thread is about, or why it can't be
//! opened.
use runique::translation::Lang;

use super::{FORM, MOST_TAGS, OPEN, either, two_after};
use crate::auto_threads::server_with;
use base_discord::{
    Refusal,
    requests::messages::{Message, menus::Choice},
    server_content::{
        emojis::PartialEmoji,
        server::{Channel, kind},
    },
};
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    screens::forms::{Form, MenuField, TextField},
    sending::calls::{Call, ComponentCall},
};
use guild_channels::threads::thread_panels::{
    applied::{AnswerStyle, AppliedPanel, PanelButton},
    opening::{OpenRefusal, Opener, refusal},
};

pub const TITLE: &str = "title";
pub const TAGS: &str = "tags";

const LONGEST_FORM_TITLE: usize = 45;
const LONGEST_TITLE: u16 = 100;
/// What Discord takes in a menu.
pub const MOST_CHOICES: usize = 25;

/// The field that holds the answer to a question.
pub fn field_of(question_id: &str) -> String {
    format!("f_{question_id}")
}

pub fn opener<'a>(call: &'a Call, guild_id: &'a str) -> Opener<'a> {
    Opener {
        guild_id,
        member_id: &call.user_id,
        role_ids: &call.role_ids,
        manages_server: call.is_privileged,
    }
}

pub async fn open(call: &ComponentCall) -> Result<(), Failed> {
    let names = two_after(OPEN, &call.custom_id);
    let (Some(guild_id), Some((panel_id, button_id))) = (call.guild_id.as_deref(), names) else {
        return Ok(());
    };
    let db = &call.engine.db;
    let panel = AppliedPanel::find(db, guild_id, panel_id).await?;
    let found = panel
        .as_ref()
        .and_then(|panel| Some((panel, panel.button(button_id)?)));
    let Some((panel, button)) = found else {
        let gone = either(
            call.lang,
            "❌ Ce panneau n’existe plus.",
            "❌ This panel no longer exists.",
        );
        return call.answer_privately(&Message::text(gone)).await;
    };
    if let Some(why) = refusal(db, panel, button, &opener(call, guild_id)).await? {
        let told = format!("❌ {}", told(call.lang, &why));
        return call.answer_privately(&Message::text(told)).await;
    }

    let mut tags = Vec::new();
    // Asked of Discord only for the buttons that offer some.
    if !button.forum_choice_tag_ids.is_empty() && button.forum_tag_ids.len() < MOST_TAGS {
        let parent_id = panel.parent_of(button);
        let server = server_with(guild_id, parent_id).await;
        let server = server.map_err(Refusal::from)?;
        let parent = (*server)
            .as_ref()
            .and_then(|server| server.channel(parent_id));
        tags = parent.map_or_else(Vec::new, |parent| choices_among(parent, button));
    }
    call.open_form(&form(panel, button, tags)).await
}

/// The tags the member picks from, as the forum still has them.
fn choices_among(parent: &Channel, button: &PanelButton) -> Vec<Choice> {
    if !matches!(parent.kind, kind::FORUM | kind::MEDIA) {
        return Vec::new();
    }
    let tags = parent.available_tags.iter();
    let offered = tags.filter(|tag| button.forum_choice_tag_ids.contains(&tag.id));
    let choices = offered.take(MOST_CHOICES).map(|tag| Choice {
        label: tag.name.clone(),
        value: tag.id.clone(),
        // Discord finds the one of a server by its identifier, whatever its name.
        emoji: match (&tag.emoji_id, &tag.emoji_name) {
            (Some(id), _) => PartialEmoji::written(&format!("_:{id}")),
            (None, Some(name)) => PartialEmoji::written(name),
            (None, None) => None,
        },
        ..Choice::default()
    });
    choices.collect()
}

fn form(panel: &AppliedPanel, button: &PanelButton, tags: Vec<Choice>) -> Form {
    let custom_id = format!("{FORM}{}:{}", panel.id, button.id);
    let title = TextField::line(TITLE).at_most(LONGEST_TITLE);
    let mut form = Form::new(custom_id, cut_text(&button.label, LONGEST_FORM_TITLE)).with(
        button.title_label.as_str(),
        hinted(title, &button.title_placeholder),
    );
    for question in &button.questions {
        let name = field_of(&question.id);
        let field = match question.style {
            AnswerStyle::Short => TextField::line(name),
            AnswerStyle::Paragraph => TextField::paragraph(name),
        };
        let field = hinted(field.at_most(question.max_length), &question.placeholder);
        let field = if question.required {
            field
        } else {
            field.optional()
        };
        form = form.with(question.label.as_str(), field);
    }
    if tags.is_empty() {
        return form;
    }
    // Those put on each post take their room first.
    let room = MOST_TAGS.saturating_sub(button.forum_tag_ids.len());
    let most = u8::try_from(tags.len().min(room)).unwrap_or(1);
    let menu = MenuField::of_choices(TAGS, tags).optional().at_most(most);
    form.with("Tags", menu)
}

fn hinted(field: TextField, hint: &str) -> TextField {
    if hint.is_empty() {
        field
    } else {
        field.hint(hint)
    }
}

fn told(lang: Lang, why: &OpenRefusal) -> String {
    match why {
        OpenRefusal::Off => either(
            lang,
            "Ce panneau est désactivé pour le moment.",
            "This panel is disabled for now.",
        ),
        OpenRefusal::Roles => either(
            lang,
            "Ce bouton est réservé à certains rôles.",
            "This button is restricted to some roles.",
        ),
        OpenRefusal::Cooldown(seconds) => {
            let left = duration(lang, *seconds);
            either(
                lang,
                format!("Patiente encore {left} avant d’ouvrir un autre fil."),
                format!("Wait {left} before opening another thread."),
            )
        }
        OpenRefusal::Limit(limit) => {
            let s = if *limit > 1 { "s" } else { "" };
            either(
                lang,
                format!(
                    "Tu as déjà {limit} fil{s} ouvert{s} avec ce bouton : ferme-en un d’abord."
                ),
                format!(
                    "You already have {limit} open thread{s} from this button: close one first."
                ),
            )
        }
    }
}

/// In the largest unit, rounded up.
pub fn duration(lang: Lang, seconds: i64) -> String {
    let rounded_up = |unit: i64| (seconds + unit - 1) / unit;
    match seconds {
        3600.. => format!("{} h", rounded_up(3600)),
        60.. => format!("{} min", rounded_up(60)),
        _ => either(lang, format!("{seconds} s"), format!("{seconds}s")),
    }
}
