//! The settings a whole server shares: `/dashboard/{guild_id}/management`. Its
//! language and its time are in `server_settings`, as the home page has them too.
mod access_rules;
mod member_file_rule;
mod section_line;

pub use access_rules::{
    AccessRules, Holders, RIGHTS, Rights, WrittenSection, keys, replace_keys, replace_roles,
    replace_roles_in,
};
pub use member_file_rule::MemberFileRule;
pub use section_line::{ALERTING, SectionLine};
