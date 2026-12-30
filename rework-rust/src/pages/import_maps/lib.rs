//! The import maps of the pages: the address and the hash of each module theirs
//! import. The same for every visitor, so each is written once.
use std::{
    collections::{BTreeMap, HashMap},
    sync::{LazyLock, PoisonError, RwLock},
};

use runique::{
    prelude::{is_dev, serde_json},
    tera::{Error, Kwargs, State, Tera, TeraResult, Value},
};
use serde::{Deserialize, Serialize};

/// Written by `scripts/modules_of_pages.mjs`.
static MODULES: LazyLock<Vec<Module>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("modules.json")).expect("modules.json is valid")
});

/// Named only when Sentry is set.
const SENTRY: &str = "sentry";

#[derive(Deserialize)]
struct Module {
    /// Under `static/`; `{lang}` is the visitor's, French or English.
    file: String,
    /// What others import it by, after `kotbo/`; none for a relative path. The
    /// browser asks for those without a version: the map gives them theirs, else a
    /// visitor keeps the old ones after an update.
    name: Option<String>,
    /// The families of pages that import it.
    pages: Vec<String>,
}

/// The family of the pages, the language, and whether Sentry is set.
type Asked = (String, &'static str, bool);

static WRITTEN: LazyLock<RwLock<HashMap<Asked, Value>>> = LazyLock::new(RwLock::default);

#[derive(Default, Serialize)]
struct ImportMap {
    imports: BTreeMap<String, String>,
    /// An `import` can't carry one. Empty in development.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    integrity: BTreeMap<String, String>,
}

/// To give to `with_tera`.
pub fn register(tera: &mut Tera) -> TeraResult<()> {
    tera.register_function("import_map", import_map);
    Ok(())
}

/// `import_map(pages="public")`: what the modules of these pages import, as JSON.
fn import_map(kwargs: Kwargs, state: &State) -> TeraResult<Value> {
    let lang = match state.get::<String>("lang")?.as_deref() {
        Some("fr") => "fr",
        _ => "en",
    };
    let has_sentry = state.get::<Value>("error_tracking")?.is_some();
    let asked = (kwargs.must_get::<String>("pages")?, lang, has_sentry);
    if is_dev() {
        return written(&asked, state);
    }
    let known = WRITTEN.read().unwrap_or_else(PoisonError::into_inner);
    if let Some(map) = known.get(&asked) {
        return Ok(map.clone());
    }
    drop(known);
    let map = written(&asked, state)?;
    let mut known = WRITTEN.write().unwrap_or_else(PoisonError::into_inner);
    known.insert(asked, map.clone());
    Ok(map)
}

fn written((pages, lang, has_sentry): &Asked, state: &State) -> TeraResult<Value> {
    let mut map = ImportMap::default();
    for module in MODULES.iter() {
        let is_named = |name: &str| module.name.as_deref() == Some(name);
        if !module.pages.contains(pages) || (is_named(SENTRY) && !has_sentry) {
            continue;
        }
        let file = Value::from(module.file.replace("{lang}", lang));
        let read = |filter: &str| -> TeraResult<String> {
            let said = state.call_filter(filter, &file, Kwargs::default())?;
            Ok(said.as_str().unwrap_or_default().to_string())
        };
        let address = read("static")?;
        let asked_as = match &module.name {
            Some(name) => format!("kotbo/{name}"),
            None => address.split('?').next().unwrap_or_default().to_string(),
        };
        let hash = read("static_integrity")?;
        if !hash.is_empty() {
            map.integrity.insert(address.clone(), hash);
        }
        map.imports.insert(asked_as, address);
    }
    if map.imports.is_empty() {
        return Err(Error::message(format!("no module for the pages `{pages}`")));
    }
    let json = serde_json::to_string(&map).map_err(|error| Error::message(error.to_string()))?;
    Ok(Value::safe_string(&json))
}
