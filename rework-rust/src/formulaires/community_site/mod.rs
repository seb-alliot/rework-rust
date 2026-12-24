//! The website of a server: `/dashboard/{guild_id}/site`, and what its visitors
//! send.
mod site_report;
mod staff_card;

pub use site_report::SiteReport;
pub use staff_card::StaffCard;
