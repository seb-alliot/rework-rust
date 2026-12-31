//! The buttons under an announcement, each with how many wishes or gifts it brought.
use runique::prelude::*;
use twilight_model::channel::{Message as Shown, message::component::Component as Part};

use base_discord::requests::messages::components::{Button, Component, Style};
use discord_shared::language::{said, said_with};
use entities_community_life::{birthday_gift as gift, birthday_wish as wish};

pub const WISH: &str = "bday:wish";
pub const GIFT: &str = "bday:gift";

/// The row of buttons with their counts; `None` for a button that isn't there.
pub fn row(wishes: Option<u64>, gifts: Option<u64>, lang: Lang) -> Option<Component> {
    let label = |name: &str, count: u64| match count {
        0 => said(lang, name),
        _ => said_with(
            lang,
            &format!("{name}_count"),
            &[("count", &count.to_string())],
        ),
    };
    let wish =
        wishes.map(|count| Button::new(Style::Primary, WISH, label("bday_wish_button", count)));
    let gift =
        gifts.map(|count| Button::new(Style::Secondary, GIFT, label("bday_gift_button", count)));
    let buttons: Vec<Button> = wish.into_iter().chain(gift).collect();
    (!buttons.is_empty()).then(|| Component::buttons(buttons))
}

/// All the parts of the announcement with its counts read again. Only the buttons it
/// already has: a setting changed since adds or removes none. `None` when a part can't be
/// written again: Discord replaces them all together, and it would be lost.
pub async fn counted_again(
    db: &ADb,
    message: &Shown,
    lang: Lang,
) -> Result<Option<Vec<Component>>, DbErr> {
    let message_id = message.id.to_string();
    let has = |name: &str| message.components.iter().any(|part| has_button(part, name));
    let wishes = if has(WISH) {
        let counted = search!(wish::Entity => MessageId eq message_id.as_str());
        Some(counted.count(db).await?)
    } else {
        None
    };
    let gifts = if has(GIFT) {
        let counted = search!(gift::Entity => MessageId eq message_id.as_str());
        Some(counted.count(db).await?)
    } else {
        None
    };
    let Some(row) = row(wishes, gifts, lang) else {
        return Ok(None);
    };
    let written = written_again(&message.components, &row);
    if written.is_none() {
        tracing::warn!(message_id, "compteurs d'anniversaire non mis à jour");
    }
    Ok(written)
}

fn has_button(part: &Part, name: &str) -> bool {
    let Part::ActionRow(row) = part else {
        return false;
    };
    row.components.iter().any(
        |part| matches!(part, Part::Button(button) if button.custom_id.as_deref() == Some(name)),
    )
}

/// The same parts, with `row` in the place of the buttons.
fn written_again(parts: &[Part], row: &Component) -> Option<Vec<Component>> {
    let written = parts.iter().map(|part| {
        Some(match part {
            Part::TextDisplay(text) => Component::text(text.content.clone()),
            Part::MediaGallery(gallery) => {
                let urls = gallery.items.iter().map(|item| item.media.url.clone());
                Component::gallery(urls)
            }
            Part::Separator(separator) => Component::separator(separator.divider.unwrap_or(true)),
            Part::Container(container) => Component::container(
                container.accent_color.flatten(),
                written_again(&container.components, row)?,
            ),
            Part::ActionRow(_) if has_button(part, WISH) || has_button(part, GIFT) => row.clone(),
            _ => return None,
        })
    });
    written.collect()
}
