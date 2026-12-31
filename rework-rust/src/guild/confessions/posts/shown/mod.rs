//! The confessions, their replies and the lines of the log as Discord shows them
//! (`confessionMessages.ts`).
mod log_entries;

use runique::translation::Lang;

use super::Target;
use base_discord::requests::messages::{
    Message,
    action_card::{MenuAction, MenuGroup},
    components::{Button, Component, Style},
};
use base_writing::bot_texts::{said, said_with};
use entities_community_life::{confession, confession_reply as reply};

pub(super) use log_entries::{Entry, Report, State, journal, staff_line};

const USUAL: u32 = 0x5865f2;
const WARNING: u32 = 0xfee75c;

/// The only button that is about no message.
const NEW: &str = "confess:new";

/// A group of the menu, under the title of who may use it.
fn group(lang: Lang, title: &str, actions: Vec<MenuAction>) -> MenuGroup {
    MenuGroup::new(said(lang, title), actions)
}

fn author_group(lang: Lang, actions: Vec<MenuAction>) -> MenuGroup {
    group(lang, "action_menu_author", actions)
}

fn staff_group(lang: Lang, actions: Vec<MenuAction>) -> MenuGroup {
    group(lang, "action_menu_staff", actions)
}

fn member_group(lang: Lang, target: &Target) -> MenuGroup {
    let report = MenuAction::new(target.custom_id("report"), said(lang, "conf_btn_report"));
    group(lang, "action_menu_member", vec![report])
}

fn removal(lang: Lang, target: &Target) -> MenuAction {
    MenuAction::dangerous(target.custom_id("delete"), said(lang, "conf_btn_delete"))
}

/// `remove` does what `delete` does: Discord refuses two actions of one name in a message.
fn staff_removal(lang: Lang, target: &Target) -> MenuAction {
    MenuAction::dangerous(target.custom_id("remove"), said(lang, "conf_btn_delete"))
        .described(said(lang, "action_access_moderator"))
}

fn revealing(lang: Lang, target: &Target) -> MenuAction {
    MenuAction::new(target.custom_id("reveal"), said(lang, "conf_btn_reveal"))
        .described(said(lang, "action_access_admin_logged"))
}

/// What the staff does of a confession or of a reply.
fn staff_actions(lang: Lang, target: &Target) -> MenuGroup {
    let actions = vec![staff_removal(lang, target), revealing(lang, target)];
    staff_group(lang, actions)
}

pub(super) fn confession(confession: &confession::Model, lang: Lang) -> Message {
    let target = Target::confession(confession.id.as_str());
    let number = confession.number.to_string();
    let title = said_with(lang, "conf_title", &[("number", &number)]);
    let text = Component::text(confession.content.as_str());
    let text = if confession.sensitive {
        let label = said(lang, "conf_sensitive");
        Component::folded(label, said(lang, "conf_sensitive_open"), vec![text])
    } else {
        text
    };
    let (expected, toggle, toggle_label) = if confession.replies_open {
        ("conf_replies_welcome", "close", "conf_btn_close")
    } else {
        ("conf_replies_none", "open", "conf_btn_open")
    };
    let sent_at = confession.created_at.and_utc().timestamp();
    let facts = format!("-# {} · <t:{sent_at}:R>", said(lang, expected));

    let mut buttons = Vec::new();
    if confession.replies_open {
        let label = said(lang, "conf_btn_reply");
        buttons.push(Button::new(
            Style::Primary,
            target.custom_id("reply"),
            label,
        ));
    }
    let new = said(lang, "conf_btn_new");
    buttons.push(Button::new(Style::Secondary, NEW, new));
    let toggle = MenuAction::new(target.custom_id(toggle), said(lang, toggle_label));
    let groups = vec![
        author_group(lang, vec![toggle, removal(lang, &target)]),
        member_group(lang, &target),
        staff_actions(lang, &target),
    ];

    let mut parts = vec![
        Component::text(format!("### {title}")),
        text,
        Component::text(facts),
    ];
    parts.extend(Component::actions(buttons, groups));
    let color = if confession.sensitive { WARNING } else { USUAL };
    Message::components(vec![Component::container(Some(color), parts)])
}

/// A reply under the `mask` its author wears.
pub(super) fn reply(reply: &reply::Model, mask: &str, lang: Lang) -> Message {
    let target = Target::reply(reply.id.as_str());
    let answered = Target::confession(reply.confession_id.as_str());
    let button = Button::new(
        Style::Secondary,
        answered.custom_id("reply"),
        said(lang, "conf_btn_reply"),
    );
    let groups = vec![
        author_group(lang, vec![removal(lang, &target)]),
        member_group(lang, &target),
        staff_actions(lang, &target),
    ];
    let mut parts = vec![
        Component::text(format!("**{mask}**")),
        Component::text(reply.content.as_str()),
    ];
    parts.extend(Component::actions(vec![button], groups));
    Message::components(vec![Component::container(Some(USUAL), parts)])
}
