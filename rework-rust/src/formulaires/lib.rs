//! The forms of Kotbo's pages, as Runique forms. Those of a module of `src/guild/` are with
//! it, in its folder `formulaires`; the others are here, one folder for each theme. What
//! several themes use is in `shared`, a crate of its own (`form_shared`).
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
pub mod administration;
pub mod billing;
pub mod bot_migration;
pub mod channels_management;
pub mod command_access;
pub mod custom_bot;
pub mod embed_builder;
pub mod linked_channels;
pub mod management_center;
pub mod network;
pub mod nicknames;
pub mod notifications;
pub mod planning;
pub mod regulation;
pub mod security;
pub mod server_backups;
pub mod server_modules;
pub mod server_settings;
pub mod updates;
pub mod user;
pub mod welcome_messages;
