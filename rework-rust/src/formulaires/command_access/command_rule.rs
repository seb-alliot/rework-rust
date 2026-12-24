//! `POST /dashboard/{guild_id}/command-access?command=…`: who may use a command,
//! and where.
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use crate::guild::economy::command_rules::{self, Rule, discord_ids};

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct CommandRule {
    pub form: Forms,
}

const ROLES: &str = "allowed_role_ids";
const CHANNELS: &str = "allowed_channel_ids";
const BLOCKED_ROLES: &str = "blocked_role_ids";
const USERS: &str = "allowed_user_ids";
const BLOCKED_USERS: &str = "blocked_user_ids";
/// The value of the button that removes the rule.
const CLEARS: &str = "clears";

fn text(name: &str) -> String {
    t(&format!("dashboard.{name}")).into_owned()
}

impl CommandRule {
    pub const NAME: &'static str = "command_rule";

    /// Shows `rule` as it is saved, among the `roles` and the `channels` of the
    /// server, each as `(id, name)`.
    pub fn show(&mut self, rule: &Rule) {
        for (name, ids, between) in [
            (ROLES, &rule.allowed_role_ids, ","),
            (CHANNELS, &rule.allowed_channel_ids, ","),
            (BLOCKED_ROLES, &rule.blocked_role_ids, ","),
            (USERS, &rule.allowed_user_ids, "\n"),
            (BLOCKED_USERS, &rule.blocked_user_ids, "\n"),
        ] {
            self.add_value(name, &ids.join(between));
        }
    }

    /// Gives the lists their choices, as `(id, name)`: before `try_form`.
    pub fn offer(&mut self, roles: Vec<(String, String)>, channels: Vec<(String, String)>) {
        let form = self.forms_mut();
        form.field_choices(ROLES, "", roles.clone());
        form.field_choices(BLOCKED_ROLES, "", roles);
        form.field_choices(CHANNELS, "", channels);
    }

    /// Writes the rule of `command`, on by itself, and answers how many rules
    /// the server has. The channels it is blocked in stay: the page doesn't
    /// show them.
    pub async fn write(&self, db: &ADb, guild_id: &str, command: &str) -> Result<usize, DbErr> {
        let mut rules = command_rules::of_server(db, guild_id).await?;
        let at = rules.iter().position(|rule| rule.command_name == command);
        let saved = at.map(|at| rules.remove(at));
        if self.text_of(CLEARS).is_empty() {
            let mut rule = saved.unwrap_or_else(|| Rule::open(command));
            rule.enabled = true;
            rule.allowed_role_ids = self.ids(ROLES);
            rule.allowed_channel_ids = self.ids(CHANNELS);
            rule.blocked_role_ids = self.ids(BLOCKED_ROLES);
            rule.allowed_user_ids = self.ids(USERS);
            rule.blocked_user_ids = self.ids(BLOCKED_USERS);
            rules.push(rule);
        }
        rules.retain(|rule| !rule.is_blank());
        command_rules::save(db, guild_id, &rules).await?;
        Ok(rules.len())
    }

    /// The identifiers of a list, or of a text with one by line.
    fn ids(&self, name: &str) -> Vec<String> {
        discord_ids(self.text_of(name).split([',', '\n']))
    }

    fn text_of(&self, name: &str) -> String {
        self.cleaned(name).unwrap_or_default()
    }
}

impl FormAccess for CommandRule {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in [ROLES, CHANNELS, BLOCKED_ROLES] {
            form.field(&ChoiceField::new(name).multiple());
        }
        form.field_placeholder(ROLES, &text("commands_roles_all"))
            .field_attr(ROLES, "aria-describedby", "command-roles-help");
        for name in [USERS, BLOCKED_USERS] {
            form.field(&TextField::textarea(name).rows(3));
            form.field_placeholder(name, &text("commands_ph_user_id"));
        }
        form.field(&HiddenField::new(CLEARS));
    }
}

impl RuniqueForm for CommandRule {}
