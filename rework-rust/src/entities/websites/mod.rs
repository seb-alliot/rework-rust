//! The website of a community and its forum.

// `model!` looks for the tables it refers to beside its own.
use entities_servers::guild;

#[path = "site/community_site.rs"]
pub mod community_site;
#[path = "site/site_asset.rs"]
pub mod site_asset;
#[path = "site_forum/site_auto_post.rs"]
pub mod site_auto_post;
#[path = "site/site_comment.rs"]
pub mod site_comment;
#[path = "site/site_daily_stat.rs"]
pub mod site_daily_stat;
#[path = "site_forum/site_forum_category.rs"]
pub mod site_forum_category;
#[path = "site_forum/site_forum_post.rs"]
pub mod site_forum_post;
#[path = "site_forum/site_forum_topic.rs"]
pub mod site_forum_topic;
#[path = "site/site_member_settings.rs"]
pub mod site_member_settings;
#[path = "site/site_page.rs"]
pub mod site_page;
#[path = "site/site_page_revision.rs"]
pub mod site_page_revision;
#[path = "site/site_report.rs"]
pub mod site_report;
#[path = "site/site_reward_log.rs"]
pub mod site_reward_log;
#[path = "site/site_slug_redirect.rs"]
pub mod site_slug_redirect;
#[path = "site/site_staff_profile.rs"]
pub mod site_staff_profile;
#[path = "site/site_template.rs"]
pub mod site_template;
#[path = "site/site_ticket_link.rs"]
pub mod site_ticket_link;
#[path = "site/site_visitor.rs"]
pub mod site_visitor;
#[path = "site/site_vote.rs"]
pub mod site_vote;
#[path = "site/site_vote_site.rs"]
pub mod site_vote_site;
