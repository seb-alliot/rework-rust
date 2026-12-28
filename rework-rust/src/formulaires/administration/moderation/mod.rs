//! What applies to every server: the accounts, the words and the sites.
mod global_admin;
mod global_ban;
mod global_word;
mod hidden_template;
mod imported_words;
mod report_decision;
mod suspended_site;

pub use global_admin::GlobalAdmin;
pub use global_ban::GlobalBan;
pub use global_word::GlobalWord;
pub use hidden_template::HiddenTemplate;
pub use imported_words::ImportedWords;
pub use report_decision::ReportDecision;
pub use suspended_site::SuspendedSite;
