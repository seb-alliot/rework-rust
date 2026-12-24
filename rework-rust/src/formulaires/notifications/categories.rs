//! The families of notifications (`NOTIFICATION_CATEGORIES` of
//! `packages/contracts`).
pub const CATEGORIES: [&str; 8] = [
    "staff",
    "planning",
    "recruitment",
    "moderation",
    "security",
    "tickets",
    "community",
    "system",
];

pub fn is_category(name: &str) -> bool {
    CATEGORIES.contains(&name)
}
