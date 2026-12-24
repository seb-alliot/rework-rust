//! The forms of Kotbo's pages, as Runique forms: one folder for each theme,
//! what several themes use in `shared`.
//!
//! A form whose fields are columns of an entity comes from it, with
//! `#[form(schema = …, fields = […])]`. Its rules are said with Runique:
//! `customize` for what the entity says too strongly or not at all,
//! `clean_field` for the rule of a field, `clean` for what goes across several.
//! `sent_as` keeps the names the page and the route know. A form without
//! columns is written by hand.
//!
//! A form holds the rules of the route it is sent to, with its texts. The
//! handler keeps the rights, the database, Discord, the journal, what it tells
//! the bot, its answer, and the rules Runique can't express:
//!
//! 1. `request.form::<F>(F::NAME)`, then `add_value` for the columns the page
//!    doesn't send;
//! 2. `ValidationForm::try_form`, which refuses what the form alone can judge;
//! 3. `save`.
//!
//! The page keeps its own markup (`data-writes`, labels, hints, buttons) and
//! puts `{% form.x.field %}` in place of the control, in a parent of the class
//! `bare-fields`, or in the `field` component that has its label.
pub mod absences;
pub mod administration;
pub mod analytics;
pub mod automod;
pub mod billing;
pub mod birthdays;
pub mod bot_migration;
pub mod campaigns;
pub mod channels_management;
pub mod clans;
pub mod command_access;
pub mod community_site;
pub mod custom_bot;
pub mod custom_forms;
pub mod discord_logs;
pub mod doing_lists;
pub mod drops;
pub mod economy;
pub mod embed_builder;
pub mod events;
pub mod fun;
pub mod giveaways;
pub mod leveling;
pub mod linked_channels;
pub mod lotteries;
pub mod management_center;
pub mod mcp_keys;
pub mod members;
pub mod message_logs;
pub mod moderation;
pub mod network;
pub mod news;
pub mod nicknames;
pub mod notifications;
pub mod onboarding;
pub mod outgoing_webhooks;
pub mod planning;
pub mod planning_reminders;
pub mod preferences;
pub mod prestige;
pub mod public_pages;
pub mod quests;
pub mod reaction_roles;
pub mod recruitment;
pub mod regulation;
pub mod reputation;
pub mod scheduled_tasks;
pub mod security;
pub mod server_backups;
pub mod server_modules;
pub mod server_settings;
pub mod shared;
pub mod simulation;
pub mod social_follows;
pub mod staff;
pub mod staff_server;
pub mod starboard;
pub mod suggestions;
pub mod tickets;
pub mod tournaments;
pub mod tutoring;
pub mod updates;
pub mod user;
pub mod welcome_experiments;
pub mod welcome_messages;
pub mod wellbeing;
pub mod workflows;
