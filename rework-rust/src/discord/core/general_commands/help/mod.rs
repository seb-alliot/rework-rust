//! `/help`: every command of the bot by category, and the details of each
//! (`apps/bot/src/commands/utility/help.ts`).
mod catalog;
mod screens;

use base_discord::{requests::messages::Message, server_content::emojis::Emojis};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::forms::{Form, TextField},
    sending::calls::{Call, CommandCall, ComponentCall, FormCall, Suggestion},
};

use catalog::{COMMANDS, Category};
use screens::Screens;

pub const HOME: &str = "help_home";
pub const SEARCH: &str = "help_search";
pub const CATEGORY_MENU: &str = "help_category_select";
pub const COMMAND_MENU: &str = "help_command_select";
/// Followed by the category, then by the command to show.
pub const PREVIOUS: &str = "help_prev:";
pub const NEXT: &str = "help_next:";
pub const SEARCH_FORM: &str = "help_search_modal";

const SEARCHED: &str = "command_name";
const LONGEST_NAME: u16 = 32;
const MOST_SUGGESTIONS: usize = 25;

/// What the member looks at.
#[derive(Clone, Copy)]
enum Place<'a> {
    Home,
    Category(Category),
    Command(&'a str),
}

impl<'a> Place<'a> {
    /// The one chosen in a menu.
    fn chosen(value: &'a str) -> Self {
        if let Some(key) = value.strip_prefix(screens::CATEGORY) {
            Self::Category(Category::named(key))
        } else if let Some(name) = value.strip_prefix(screens::COMMAND) {
            Self::Command(name)
        } else {
            Self::Home
        }
    }

    async fn drawn(self, call: &Call) -> Message {
        let screens = Screens {
            lang: call.lang,
            emojis: Emojis::of_discord().await,
        };
        match self {
            Self::Home => screens.home(),
            Self::Category(category) => screens.category(category),
            Self::Command(name) => match catalog::named(name) {
                Some(command) => screens.command(command),
                None => screens.home(),
            },
        }
    }
}

pub async fn show(call: &CommandCall) -> Result<(), Failed> {
    let asked = call.text("cmd").map(|name| name.trim().to_lowercase());
    let Some(asked) = asked.filter(|name| !name.is_empty()) else {
        return call.answer_privately(&Place::Home.drawn(call).await).await;
    };
    if catalog::named(&asked).is_some() {
        let details = Place::Command(&asked).drawn(call).await;
        return call.answer_privately(&details).await;
    }
    tell(call, "help_command_unknown", &asked).await?;
    let home = Place::Home.drawn(call).await;
    call.follow_up_privately(&home).await?;
    Ok(())
}

pub async fn complete(call: &CommandCall) -> Result<(), Failed> {
    let typed = call.typed().map_or("", |(_, typed)| typed).to_lowercase();
    let names = COMMANDS.iter().map(|command| &command.name);
    let suggestions = names
        .filter(|name| name.contains(&typed))
        .take(MOST_SUGGESTIONS)
        .map(|name| Suggestion {
            name: format!("/{name}"),
            value: name.clone(),
        });
    call.suggest(&Vec::from_iter(suggestions)).await
}

pub async fn go_home(call: &ComponentCall) -> Result<(), Failed> {
    call.update(Place::Home.drawn(call).await).await
}

pub async fn choose(call: &ComponentCall) -> Result<(), Failed> {
    let chosen = call.values.first().map_or("", String::as_str);
    call.update(Place::chosen(chosen).drawn(call).await).await
}

/// The command before or after the one shown.
pub async fn turn(call: &ComponentCall) -> Result<(), Failed> {
    let name = call.custom_id.rsplit(':').next().unwrap_or_default();
    call.update(Place::Command(name).drawn(call).await).await
}

pub async fn ask_what(call: &ComponentCall) -> Result<(), Failed> {
    let field = TextField::line(SEARCHED)
        .hint(said(call.lang, "help_search_input_placeholder"))
        .at_most(LONGEST_NAME);
    let form = Form::new(SEARCH_FORM, said(call.lang, "help_search_modal_title"))
        .with(said(call.lang, "help_search_input_label"), field);
    call.open_form(&form).await
}

pub async fn search(call: &FormCall) -> Result<(), Failed> {
    let searched = call.text(SEARCHED).unwrap_or_default();
    let searched = searched.trim().to_lowercase();
    match catalog::nearest(&searched) {
        Some(command) => {
            let details = Place::Command(&command.name).drawn(call).await;
            call.update(details).await
        }
        None => tell(call, "help_command_not_found", &searched).await,
    }
}

/// Tells that no command has this `name`.
async fn tell(call: &Call, text: &str, name: &str) -> Result<(), Failed> {
    let error = Emojis::of_discord().await.draw(":error:");
    let text = said_with(call.lang, text, &[("name", name)]);
    call.answer_privately(&Message::text(format!("{error} {text}")))
        .await
}
