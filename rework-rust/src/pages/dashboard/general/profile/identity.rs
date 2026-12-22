//! Who the profile is about: the card above its tabs.
use runique::prelude::*;

use super::saved::{CommunityProfile, StaffMember, filled};
use crate::auth::session::Session;

/// The page's policy refuses the images of anyone else.
const DISCORD_IMAGES: &str = "https://cdn.discordapp.com/";
/// The avatar Discord gives to who has none: the same for everyone.
const NO_AVATAR: &str = "/embed/avatars/";
/// Behind the initial of who has no avatar, picked by their id.
const COLORS: [&str; 10] = [
    "#7c3aed", "#2563eb", "#0891b2", "#059669", "#ca8a04", "#ea580c", "#dc2626", "#db2777",
    "#4f46e5", "#475569",
];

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
            .or(own)
            .filter(|url| url.starts_with(DISCORD_IMAGES) && !url.contains(NO_AVATAR));
        let initial = name
            .trim()
            .chars()
            .next()
            .map_or_else(|| "?".to_string(), |letter| letter.to_uppercase().collect());
        Self {
            name: name.to_string(),
            username: username.to_string(),
            id: id.to_string(),
            avatar_url,
            initial,
            color: color_of(id),
            grade: staff.map(|staff| Grade {
                name: staff.grade.clone(),
                icon: grade_icon(&staff.grade),
            }),
        }
    }
}

/// The same color as the Svelte dashboard draws for that id.
fn color_of(seed: &str) -> &'static str {
    let hash = seed.encode_utf16().fold(0x811c_9dc5_u32, |hash, unit| {
        (hash ^ u32::from(unit)).wrapping_mul(0x0100_0193)
    });
    COLORS[hash as usize % COLORS.len()]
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
