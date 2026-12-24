//! `POST /dashboard/{guild_id}/command-access`: the commands shown, turned on or
//! off together.
use runique::{prelude::*, utils::aliases::ADb};

use crate::guild::economy::command_rules;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct CommandSwitches {
    pub form: Forms,
}

/// Every command the page showed: the others stay as they are.
const SHOWN: &str = "shown";
/// Those of them whose box is checked.
const ON: &str = "on";
/// Discord's own limit.
const LONGEST_NAME: usize = 32;

impl CommandSwitches {
    pub const NAME: &'static str = "command_switches";

    /// Writes them, and answers how many rules the server has.
    pub async fn write(&self, db: &ADb, guild_id: &str) -> Result<usize, DbErr> {
        let [shown, on] = [SHOWN, ON].map(|name| self.cleaned::<String>(name).unwrap_or_default());
        let on: Vec<_> = names(&on).collect();
        let switched: Vec<_> = names(&shown)
            .map(|name| (name, on.contains(&name)))
            .collect();
        let mut rules = command_rules::of_server(db, guild_id).await?;
        command_rules::switch(&mut rules, &switched);
        rules.retain(|rule| !rule.is_blank());
        command_rules::save(db, guild_id, &rules).await?;
        Ok(rules.len())
    }
}

fn names(sent: &str) -> impl Iterator<Item = &str> {
    sent.split(',')
        .map(str::trim)
        .filter(|name| (1..=LONGEST_NAME).contains(&name.chars().count()))
}

impl FormAccess for CommandSwitches {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        // The page draws them, a switch beside each command.
        form.field(&HiddenField::new(SHOWN));
        form.field(&HiddenField::new(ON));
    }
}

impl RuniqueForm for CommandSwitches {}
