//! The tickets and the wellbeing follow-up.

// `model!` looks for the tables it refers to beside its own.
use entities_servers::guild;

#[path = "wellbeing/guild_network.rs"]
pub mod guild_network;
#[path = "wellbeing/guild_network_member.rs"]
pub mod guild_network_member;
#[path = "tickets/ticket.rs"]
pub mod ticket;
#[path = "tickets/ticket_blacklist.rs"]
pub mod ticket_blacklist;
#[path = "tickets/ticket_github_integration.rs"]
pub mod ticket_github_integration;
#[path = "tickets/ticket_kb_article.rs"]
pub mod ticket_kb_article;
#[path = "tickets/ticket_macro.rs"]
pub mod ticket_macro;
#[path = "ticket_satisfaction/ticket_satisfaction.rs"]
pub mod ticket_satisfaction;
#[path = "tickets/ticket_staff_signature.rs"]
pub mod ticket_staff_signature;
#[path = "tickets/ticket_transcript_storage.rs"]
pub mod ticket_transcript_storage;
#[path = "tickets/ticket_web_message.rs"]
pub mod ticket_web_message;
#[path = "tickets/transcript.rs"]
pub mod transcript;
#[path = "wellbeing/wellbeing_break_glass_log.rs"]
pub mod wellbeing_break_glass_log;
#[path = "wellbeing/wellbeing_case.rs"]
pub mod wellbeing_case;
#[path = "wellbeing/wellbeing_case_attachment.rs"]
pub mod wellbeing_case_attachment;
#[path = "wellbeing/wellbeing_case_event.rs"]
pub mod wellbeing_case_event;
#[path = "wellbeing/wellbeing_case_note.rs"]
pub mod wellbeing_case_note;
#[path = "wellbeing/wellbeing_case_task.rs"]
pub mod wellbeing_case_task;
#[path = "wellbeing/wellbeing_config.rs"]
pub mod wellbeing_config;
#[path = "wellbeing/wellbeing_distress_signal.rs"]
pub mod wellbeing_distress_signal;
#[path = "wellbeing/wellbeing_profile.rs"]
pub mod wellbeing_profile;
#[path = "wellbeing/wellbeing_profile_note.rs"]
pub mod wellbeing_profile_note;
#[path = "wellbeing/wellbeing_reporter_message.rs"]
pub mod wellbeing_reporter_message;
