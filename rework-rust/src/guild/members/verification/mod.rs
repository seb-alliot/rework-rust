//! How a newcomer proves who they are.
mod captcha;
mod completion;
pub mod discord_answer;
mod discord_proof;
mod pending;
pub mod security_verification;
pub mod settings_changes;
pub mod start_message;
pub mod verification_sign_in;
pub mod visitor_answers;

pub use completion::give_verified_role;
