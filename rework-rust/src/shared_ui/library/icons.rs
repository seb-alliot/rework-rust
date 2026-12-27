//! Icônes Papicons et Lucide, figées en SVG par `scripts/icons.mjs`.
use std::sync::OnceLock;

use runique::prelude::serde_json::{self, Value as Json};
use runique::tera::{Kwargs, State, TeraResult, Value};

const FALLBACK: &str = r#"<svg width="24" height="24" viewBox="0 0 24 24" fill="none" aria-hidden="true" focusable="false"><circle cx="12" cy="12" r="9" fill="currentColor"/></svg>"#;

fn table() -> &'static Json {
    static TABLE: OnceLock<Json> = OnceLock::new();
    TABLE.get_or_init(|| {
        serde_json::from_str(include_str!("icons.json")).expect("icons.json valide")
    })
}

fn find(name: &str) -> Option<&'static str> {
    let lower = name.trim().to_lowercase();
    let names = &table()["names"];
    let index = names
        .get(&lower)
        .or_else(|| names.get(lower.replace(['_', ' '], "-")))?
        .as_u64()?;
    table()["svgs"][index as usize].as_str()
}

/// `kotbo_icon(name="bell", size=16)`. Un nom inconnu donne un disque, comme côté Svelte.
pub fn icon(kwargs: Kwargs, _: &State) -> TeraResult<Value> {
    let name = kwargs.must_get::<String>("name")?;
    let size = kwargs.get::<u32>("size")?.unwrap_or(24);
    let svg = find(&name).unwrap_or(FALLBACK).replacen(
        r#"width="24" height="24""#,
        &format!(r#"width="{size}" height="{size}""#),
        1,
    );
    Ok(Value::safe_string(&svg))
}
