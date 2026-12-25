//! The sanctions and their appeals.

// `model!` looks for the tables it refers to beside its own.
use entities_questionnaires::custom_form;
use entities_servers::guild;

#[path = "appeals/ban_appeal.rs"]
pub mod ban_appeal;
#[path = "appeals/ban_appeal_blacklist.rs"]
pub mod ban_appeal_blacklist;
#[path = "appeals/ban_appeal_config.rs"]
pub mod ban_appeal_config;
#[path = "appeals/ban_appeal_sanction.rs"]
pub mod ban_appeal_sanction;
#[path = "moderation/ban_hygiene_record.rs"]
pub mod ban_hygiene_record;
#[path = "moderation/code_police_rule.rs"]
pub mod code_police_rule;
#[path = "moderation/linked_account.rs"]
pub mod linked_account;
#[path = "moderation/linked_account_primary.rs"]
pub mod linked_account_primary;
#[path = "moderation/sanction.rs"]
pub mod sanction;
#[path = "moderation/sanction_deletion.rs"]
pub mod sanction_deletion;
#[path = "moderation/sanction_evidence_file.rs"]
pub mod sanction_evidence_file;
#[path = "moderation/sanction_report.rs"]
pub mod sanction_report;
#[path = "moderation/sanction_table.rs"]
pub mod sanction_table;
#[path = "moderation/sanction_tier.rs"]
pub mod sanction_tier;
