//! The members a page names, with the way to their file.
use runique::prelude::*;

use crate::dashboard::{
    layout::page_frame::Overview,
    shared::page::{member_visit::Visit, page_links::link_to},
};

/// The page's policy refuses the images of anyone else.
const DISCORD_IMAGES: &str = "https://cdn.discordapp.com/";

/// As `linked_user` of `components/data/user.html` takes it.
#[derive(Serialize)]
pub struct ShownMember {
    pub id: String,
    /// Their id for who left.
    pub name: String,
    pub avatar_url: Option<String>,
    /// Their file; `None` for who may not see the members.
    pub file: Option<String>,
}

/// Names the members for who reads the page.
pub struct MemberFiles<'a> {
    guild_id: &'a str,
    sees_members: bool,
}

impl<'a> MemberFiles<'a> {
    pub fn of(visit: &'a Visit, state: &Overview) -> Self {
        Self {
            guild_id: visit.guild_id(),
            sees_members: visit.member.access.can_manage_settings() || state.may_view("members"),
        }
    }

    /// Whether the members lead to their file.
    pub fn are_open(&self) -> bool {
        self.sees_members
    }

    pub fn show(&self, id: &str, name: Option<&str>, avatar_url: Option<&str>) -> ShownMember {
        ShownMember {
            id: id.to_string(),
            name: name
                .filter(|name| !name.is_empty())
                .unwrap_or(id)
                .to_string(),
            avatar_url: avatar_url
                .filter(|url| url.starts_with(DISCORD_IMAGES))
                .map(str::to_string),
            file: self
                .sees_members
                .then(|| link_to(self.guild_id, &format!("/members/{id}"))),
        }
    }
}
