//! Who the profile is about: the card above its tabs.
use runique::prelude::*;

use super::saved::{CommunityProfile, StaffMember, filled};
use base::auth::session::Session;
use pages_core::dashboard::shared::people::initial_avatars::{
    DISCORD_IMAGES, color_of, initial_of, own_avatar,
};

#[derive(Serialize)]
pub struct Identity {
    name: String,
    username: String,
    id: String,
    avatar_url: Option<String>,
    initial: String,
    color: &'static str,
    grade: Option<Grade>,
}

#[derive(Serialize)]
struct Grade {
    name: String,
    icon: &'static str,
}

impl Identity {
    /// `session`: the reader, whose own name and avatar fill what the bot
    /// doesn't give on their own profile.
    pub fn of(
        id: &str,
        staff: Option<&StaffMember>,
        community: Option<&CommunityProfile>,
        session: &Session,
        is_own: bool,
    ) -> Self {
        let staff_name = staff.and_then(|staff| filled(&staff.display_name));
        let staff_username = staff.and_then(|staff| filled(&staff.username));
        let staff_avatar = staff.and_then(|staff| filled(&staff.avatar_url));
        let shown_name = community.and_then(|community| filled(&community.display_name));
        let community_username = community.and_then(|community| filled(&community.username));
        let community_avatar = community.and_then(|community| filled(&community.avatar));

        let name = staff_name
            .or(shown_name)
            .or(community_username)
            .unwrap_or(&session.username);
        let username = community_username
            .or(staff_username)
            .unwrap_or(&session.username);
        let own = session
            .avatar
            .as_deref()
            .filter(|hash| is_own && !hash.is_empty())
            .map(|hash| format!("{DISCORD_IMAGES}avatars/{}/{hash}.png", session.user_id));
        let avatar_url = staff_avatar
            .or(community_avatar)
            .map(str::to_string)
            .or(own);
        Self {
            name: name.to_string(),
            username: username.to_string(),
            id: id.to_string(),
            avatar_url: own_avatar(avatar_url.as_deref()),
            initial: initial_of(name),
            color: color_of(id),
            grade: staff.map(|staff| Grade {
                name: staff.grade.clone(),
                icon: grade_icon(&staff.grade),
            }),
        }
    }
}

fn grade_icon(grade: &str) -> &'static str {
    let grade = grade.to_lowercase();
    let has = |part: &str| grade.contains(part);
    if has("fondateur") || has("direction") {
        "crown"
    } else if has("admin") {
        "shield"
    } else if has("manager") || has("responsable") {
        "shield-check"
    } else if has("mod") {
        "shield-half"
    } else if has("dev") {
        "code"
    } else if has("helper") || has("test") {
        "life-buoy"
    } else {
        "badge"
    }
}
