//! How the items of the plan are written.
use super::{Audience, Item, Kind, Name};

pub(super) const fn item(
    key: &'static str,
    section: &'static str,
    kind: Kind,
    name: &'static str,
) -> Item {
    Item {
        key,
        section,
        kind,
        parent: None,
        name: Name::OfBot(name),
        wiring: None,
        audience: Audience::Member,
        read_only: false,
        required: false,
        module_id: None,
        linked_to: None,
        depends_on: None,
    }
}

pub(super) const fn role(key: &'static str, section: &'static str, name: &'static str) -> Item {
    Item {
        required: true,
        ..item(key, section, Kind::Role, name)
    }
}

pub(super) const fn category(key: &'static str, section: &'static str, name: &'static str) -> Item {
    item(key, section, Kind::Category, name)
}

/// A text channel in the category `parent`.
pub(super) const fn text(
    key: &'static str,
    section: &'static str,
    parent: &'static str,
    name: &'static str,
) -> Item {
    Item {
        parent: Some(parent),
        ..item(key, section, Kind::Text, name)
    }
}

pub(super) const fn voice(
    key: &'static str,
    section: &'static str,
    parent: &'static str,
    name: &'static str,
) -> Item {
    Item {
        kind: Kind::Voice,
        ..text(key, section, parent, name)
    }
}

/// `linked_to`: the channel that turns the module on.
pub(super) const fn module(
    key: &'static str,
    module_id: &'static str,
    linked_to: Option<&'static str>,
    name: Name,
) -> Item {
    Item {
        name,
        module_id: Some(module_id),
        linked_to,
        ..item(key, "modules", Kind::Module, "")
    }
}

pub(super) const fn wired(wiring: &'static str, item: Item) -> Item {
    Item {
        wiring: Some(wiring),
        ..item
    }
}

pub(super) const fn open_to(audience: Audience, item: Item) -> Item {
    Item { audience, ..item }
}

pub(super) const fn read_only(item: Item) -> Item {
    Item {
        read_only: true,
        ..item
    }
}

pub(super) const fn required(item: Item) -> Item {
    Item {
        required: true,
        ..item
    }
}

/// An item of the captcha, which is taken whole and gives the member role.
pub(super) const fn of_captcha(item: Item) -> Item {
    Item {
        depends_on: Some("role.member"),
        ..required(item)
    }
}
