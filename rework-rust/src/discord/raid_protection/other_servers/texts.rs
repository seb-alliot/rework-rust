//! Where in a message an invitation or a link to a server may be, and those found there.
// Bot: otherServersFilter.ts, `messageTexts`, `extractInviteCodes`, `extractGuildLinks`.
use std::slice;

use runique::prelude::{LazyLock, Regex};
use twilight_model::{
    channel::message::{Component, Embed},
    gateway::payload::incoming::MessageCreate,
};

const MOST_INVITATIONS: usize = 10;

static INVITATION: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)(?:https?://)?(?:(?:www|ptb|canary)\.)?(?:discord(?:app)?\s*\.\s*com\s*/\s*invite|discord\s*\.\s*gg)\s*/\s*([a-z0-9-]{2,32})",
    )
});

/// To a channel or an event.
static LINK: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)(?:https?://)?(?:(?:www|ptb|canary)\.)?discord(?:app)?\.com/(?:channels|events)/([0-9]{17,20})/",
    )
});

fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("the patterns of the links to a server are valid")
}

/// All that is written in the message and in those it forwards, without the letters nobody
/// sees.
pub(super) fn of_message(message: &MessageCreate) -> Vec<String> {
    let mut texts = vec![message.content.as_str()];
    add_embeds(&mut texts, &message.embeds);
    add_links(&mut texts, &message.components);
    for forwarded in &message.message_snapshots {
        let forwarded = &forwarded.message;
        texts.push(&forwarded.content);
        add_embeds(&mut texts, &forwarded.embeds);
        add_links(&mut texts, &forwarded.components);
    }
    let is_invisible = |letter: char| {
        matches!(
            letter,
            '\u{200B}'..='\u{200D}' | '\u{2060}' | '\u{FEFF}' | '\u{AD}'
        )
    };
    let texts = texts.into_iter().filter(|text| !text.is_empty());
    texts.map(|text| text.replace(is_invisible, "")).collect()
}

fn add_embeds<'a>(texts: &mut Vec<&'a str>, embeds: &'a [Embed]) {
    for embed in embeds {
        texts.extend(embed.title.as_deref());
        texts.extend(embed.description.as_deref());
        texts.extend(embed.url.as_deref());
        texts.extend(embed.footer.as_ref().map(|footer| footer.text.as_str()));
        if let Some(author) = &embed.author {
            texts.push(&author.name);
            texts.extend(author.url.as_deref());
        }
        for field in &embed.fields {
            texts.extend([field.name.as_str(), field.value.as_str()]);
        }
    }
}

/// Where the buttons lead.
fn add_links<'a>(texts: &mut Vec<&'a str>, components: &'a [Component]) {
    for component in components {
        match component {
            Component::ActionRow(row) => add_links(texts, &row.components),
            Component::Container(container) => add_links(texts, &container.components),
            Component::Section(section) => {
                add_links(texts, &section.components);
                add_links(texts, slice::from_ref(&*section.accessory));
            }
            Component::Button(button) => texts.extend(button.url.as_deref()),
            _ => {}
        }
    }
}

/// The codes of the invitations, each once.
pub(super) fn invitations_in(texts: &[String]) -> Vec<&str> {
    let mut codes = found_by(&INVITATION, texts);
    codes.truncate(MOST_INVITATIONS);
    codes
}

/// The servers the links lead to, each once.
pub(super) fn servers_linked_in(texts: &[String]) -> Vec<&str> {
    found_by(&LINK, texts)
}

fn found_by<'a>(pattern: &Regex, texts: &'a [String]) -> Vec<&'a str> {
    let mut found = Vec::new();
    for text in texts {
        let named = pattern.captures_iter(text).filter_map(|link| link.get(1));
        for name in named.map(|name| name.as_str()) {
            if !found.contains(&name) {
                found.push(name);
            }
        }
    }
    found
}
