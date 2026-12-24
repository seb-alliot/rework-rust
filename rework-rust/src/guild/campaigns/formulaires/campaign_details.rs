//! `POST /dashboard/{guild_id}/campaigns/messages/new` and `…/{campaign_id}/save`: a
//! campaign, whom it reaches and its messages, which are written together
//! (`guild::campaigns::changes`). `POST /campaigns/audience` reads the audience alone.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use form_shared::settings_parts::{field_text, ids_sent, several_ids};

/// The messages, by their number, in the order they are written.
const ORDER: &str = "step";
const TEXTS: [&str; 5] = [
    "name",
    "description",
    "startAt",
    "targetGuildIds",
    "inviteCode",
];
const ROLES: [&str; 2] = ["audienceRoleIds", "audienceExcludeRoleIds"];
const LIMITS: [&str; 3] = [
    "audienceMinLevel",
    "audienceMinTenureDays",
    "audienceInactiveDays",
];

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct CampaignDetails {
    pub form: Forms,
}

/// A number no message of the form has: `query` holds theirs.
pub fn free_step(query: &str) -> usize {
    let taken = query
        .split('&')
        .filter_map(|sent| sent.strip_prefix("step=")?.parse::<usize>().ok());
    taken.fold(0, |free, at| Ord::max(free, at.saturating_add(1)))
}

impl CampaignDetails {
    pub const NAME: &'static str = "campaign";

    /// What the route reads. `instant`: the date written, on the clock of the server.
    /// `sent`: everything the form holds, for the messages: there are as many as wanted.
    pub fn body(&self, sent: &StrMap, instant: impl Fn(&str) -> Value) -> Value {
        let form = &self.form;
        let mut body = audience_in(form);
        for name in ["name", "description", "inviteCode"] {
            body[name] = json!(field_text(form, name));
        }
        body["startAt"] = match field_text(form, "startAt") {
            "" => Value::Null,
            date => instant(date),
        };
        let servers = field_text(form, "targetGuildIds").split([',', '\n']);
        let servers: Vec<&str> = servers
            .map(str::trim)
            .filter(|server| !server.is_empty())
            .collect();
        body["targetGuildIds"] = json!(servers);
        let steps = ids_sent(form, ORDER);
        let steps: Vec<Value> = steps.iter().map(|at| step_in(sent, at)).collect();
        body["steps"] = json!(steps);
        body
    }
}

fn step_in(sent: &StrMap, at: &str) -> Value {
    let part = |name: &str| sent.get(&format!("step_{at}_{name}"));
    json!({
        "offsetMinutes": part("offsetMinutes"),
        "delivery": part("delivery"),
        "channelId": part("channelId"),
        "content": part("content"),
        // The page doesn't show it, but writing the messages writes it again.
        "embed": {
            "title": part("embedTitle"),
            "description": part("embedDescription"),
            "color": part("embedColor"),
            "imageUrl": part("embedImageUrl"),
        },
    })
}

impl FormAccess for CampaignDetails {
    impl_form_access!();

    // Drawn by the page: its lists keep what is saved, even gone from Discord.
    fn register_fields(form: &mut Forms) {
        for name in TEXTS {
            form.field(&TextField::plaintext(name));
        }
        audience(form);
        several_ids(form, ORDER);
    }
}

#[async_trait]
impl RuniqueForm for CampaignDetails {
    async fn clean(&mut self) -> Result<(), StrMap> {
        if !field_text(&self.form, "name").is_empty() {
            return Ok(());
        }
        let why = t("dashboard.camp_name_required").into_owned();
        Err(StrMap::from([("name".to_string(), why)]))
    }
}

/// Whom the campaign being written reaches, whatever the rest of its form holds.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct CampaignAudience {
    pub form: Forms,
}

impl CampaignAudience {
    pub fn body(&self) -> Value {
        audience_in(&self.form)
    }
}

impl FormAccess for CampaignAudience {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        audience(form);
    }
}

impl RuniqueForm for CampaignAudience {}

fn audience(form: &mut Forms) {
    for name in ROLES {
        several_ids(form, name);
    }
    for name in LIMITS {
        form.field(&TextField::plaintext(name));
    }
}

fn audience_in(form: &Forms) -> Value {
    let mut body = json!({});
    for name in ROLES {
        body[name] = json!(ids_sent(form, name));
    }
    // An empty one is no limit.
    for name in LIMITS {
        body[name] = json!(field_text(form, name));
    }
    body
}
