//! Opening a ticket in the name of a member.
use super::{input, target};
use crate::effects::{Around, Refused};
use base_discord::server_content::channels;
use base_writing::sent_values::cut_text;
use guild_tickets::cycle::{
    Actor,
    opening::{Automated, open_by_automation},
};
use guild_workflows::{
    effects::{Inputs, Outputs},
    values::{ChannelValue, as_text, written},
};

const LONGEST_SUBJECT: usize = 100;
/// The one of an automation that says none.
const USUAL_SUBJECT: &str = "Ticket automatique";

pub(super) async fn open(around: &Around<'_>, inputs: &Inputs) -> Result<Outputs, Refused> {
    const ACTION: &str = "Ouvrir un ticket";

    let member = target(around, inputs).await?;
    let text = |name: &str| as_text(input(inputs, name));
    let (subject, kind, name) = (text("subject"), text("type"), text("name"));
    let asked = Automated {
        type_id: &kind,
        channel_name: &name,
        subject: match cut_text(&subject, LONGEST_SUBJECT) {
            "" => USUAL_SUBJECT,
            subject => subject,
        },
    };
    let user = Actor {
        id: member.id(),
        username: &member.user.username,
    };
    let opened = open_by_automation(around.engine, around.here, user, asked).await;
    let ticket = opened.map_err(|why| Refused::of(ACTION, why))?;

    // Read again: Discord writes the name of a channel its own way.
    let channel_id = ticket.channel_id.unwrap_or_default();
    let found = channels::read(&channel_id).await.ok().flatten();
    let category = found.as_ref().and_then(|found| {
        let category = around.server.channel(found.parent_id.as_deref()?)?;
        Some(category.name.clone())
    });
    let channel = ChannelValue {
        id: channel_id,
        name: found.map(|found| found.name).unwrap_or_default(),
        category_name: category,
    };
    Ok(Outputs::from_iter([(
        "channel".to_string(),
        written(&channel),
    )]))
}
