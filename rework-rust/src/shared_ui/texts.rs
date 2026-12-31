//! What the shared components say, in the language of the page: `library/` calls these
//! where the library wrote French (`scripts/shared_ui/texts.py`).
use runique::{
    tera::{Kwargs, State, TeraResult},
    translation::current_lang,
};

use base_writing::format::day_of;
use tools::writing::{
    clock::short_day,
    translated_texts::{decimal, filled, text as said},
};

const KEY: &str = "key";

/// `kotbo_text(key="anx_top_total", value="12")`: a text of `locales/{fr,en}/dashboard.json`,
/// each `{value}` in it being replaced.
pub fn text(kwargs: Kwargs, _: &State) -> TeraResult<String> {
    let whole = said(&kwargs.must_get::<String>(KEY)?);
    Ok(kwargs
        .iter()
        .filter_map(|(name, value)| Some((name.as_str()?, value)))
        .filter(|(name, _)| *name != KEY)
        .fold(whole, |whole, (name, value)| {
            filled(whole, name, &value.to_string())
        }))
}

/// `kotbo_number(value=1234.56, digits=1)`: `1 234,6` or `1,234.6`.
pub fn number(kwargs: Kwargs, _: &State) -> TeraResult<String> {
    let digits = kwargs.get::<usize>("digits")?.unwrap_or(1);
    Ok(decimal(kwargs.must_get::<f64>("value")?, digits))
}

/// `kotbo_day(day="2026-12-21")`: `21 déc.` or `Dec 21`; what isn't a day stays as it is.
pub fn day(kwargs: Kwargs, _: &State) -> TeraResult<String> {
    let written = kwargs.must_get::<String>("day")?;
    Ok(day_of(&written).map_or(written, short_day))
}

/// `kotbo_lang()`: `fr` or `en`, for the scripts that write dates.
pub fn lang(_: Kwargs, _: &State) -> TeraResult<String> {
    Ok(current_lang().code().to_string())
}
