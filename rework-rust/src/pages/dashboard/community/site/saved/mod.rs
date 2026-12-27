//! What is known of a community site, as `/api/site-admin/{guild}` gives it.
mod audience;
mod forum;
mod pages;

pub use audience::{AnalyticsAnswer, Funnel, Report, VoteSite, VotesAnswer};
pub use forum::{
    CatalogAnswer, CatalogChannel, CatalogRole, ForumAnswer, ForumCategory, ForumChannel, ForumPost,
};
pub use pages::{
    Asset, AssetsAnswer, Comment, CommentsAnswer, NavItem, PageSummary, Rights, Site, SiteState,
    StaffProfile, StaffProfileAnswer,
};
