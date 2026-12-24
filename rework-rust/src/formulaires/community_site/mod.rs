//! The website of a server: `/dashboard/{guild_id}/site`, and what its visitors
//! send.
mod growth_dialogs;
mod page_parts;
mod settings_cards;
mod site_look;
mod site_menu;
mod site_report;
mod staff_card;

pub use growth_dialogs::{ForumCategoryCard, VoteSiteCard};
pub use page_parts::{NewSite, NewSitePage, SharedTemplate};
pub use settings_cards::{
    AutomaticSite, MOST_ANNOUNCED_CHANNELS, SiteSettings, USUAL_HOUR, USUAL_SHORTEST, USUAL_TAG,
    USUAL_WEEKDAY, tag_of,
};
pub use site_look::SiteLook;
pub use site_menu::SiteMenu;
pub use site_report::SiteReport;
pub use staff_card::StaffCard;
