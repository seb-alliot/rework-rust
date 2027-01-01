//! The rules of a server, its sanctions and their appeals:
//! `/dashboard/{guild_id}/regulation` and `/dashboard/{guild_id}/security/sanctions`.
mod appeal_settings;
mod evidence_file;
mod regulation_article;
mod sanction_deeds;

pub use appeal_settings::AppealSettings;
pub use evidence_file::EvidenceFile;
pub use regulation_article::RegulationArticle;
pub use sanction_deeds::{AppealReply, ImportedSanctions, WrittenReport};
