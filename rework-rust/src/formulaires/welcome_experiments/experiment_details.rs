//! `POST /dashboard/{guild_id}/announcement/experiments/tests/new` and
//! `…/tests/{test_id}/save`: a test of the welcome, with the versions it compares,
//! which are written together (`guild::welcome_experiments`).
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use crate::formulaires::shared::settings_parts::{id_sent, ids_sent, several_ids, written};

const TEXTS: [&str; 3] = ["name", "hypothesis", "primaryMetric"];
/// The versions, by their number, the control first.
const ORDER: &str = "variant";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ExperimentDetails {
    pub form: Forms,
}

impl ExperimentDetails {
    pub const NAME: &'static str = "experiment";

    /// What the route reads. `sent`: everything the form holds, for the versions.
    pub fn body(&self, sent: &StrMap) -> Value {
        let form = &self.form;
        let versions: Vec<Value> = ids_sent(form, ORDER)
            .iter()
            .map(|at| version(sent, at))
            .collect();
        json!({
            "name": written(form, "name"),
            "hypothesis": id_sent(form, "hypothesis"),
            "primaryMetric": written(form, "primaryMetric"),
            "variants": versions,
        })
    }
}

fn version(sent: &StrMap, at: &str) -> Value {
    let part = |name: &str| {
        let field = sent.get(&format!("{ORDER}_{at}_{name}"));
        field.map(|text| text.trim()).unwrap_or_default()
    };
    // One without a weight gets the smallest.
    let weight = part("weight").parse::<f64>().ok();
    let weight = weight.filter(|weight| *weight != 0.0).unwrap_or(1.0);
    // Anything else follows the settings of the server.
    let choice = |name: &str| match part(name) {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    };
    json!({
        "name": part("name"),
        "weight": weight,
        "message": Some(part("message")).filter(|message| !message.is_empty()),
        "imageEnabled": choice("imageEnabled"),
        "threadEnabled": choice("threadEnabled"),
    })
}

impl FormAccess for ExperimentDetails {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in TEXTS {
            form.field(&TextField::plaintext(name));
        }
        several_ids(form, ORDER);
    }
}

#[async_trait]
impl RuniqueForm for ExperimentDetails {
    async fn clean(&mut self) -> Result<(), StrMap> {
        if !written(&self.form, "name").is_empty() {
            return Ok(());
        }
        let why = t("dashboard.wx_error_name").into_owned();
        Err(StrMap::from([("name".to_string(), why)]))
    }
}
