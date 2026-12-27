//! `kotbo-ui`, the components Kotbo's projects share, called as `<kotbo.…>` in the templates.
//!
//! `library/` is a copy that `scripts/shared_ui/adapt.py` writes from their repository, never
//! edited by hand: there, no inline style (our CSP refuses them), and every class starts with
//! `kotbo-`, since many of their names were also ours. The components are called as
//! their documentation says.
use runique::{
    prelude::serde_json,
    tera::{Error, Kwargs, State, Tera, TeraResult, Value},
};

#[path = "library/icons.rs"]
mod icons;
#[path = "library/sparkline.rs"]
mod sparkline;

pub const CSS: &str = include_str!("library/kotbo.css");
/// `inline_styles.js` comes first: the others read the styles it sets.
pub const JS: &str = concat!(
    include_str!("inline_styles.js"),
    include_str!("library/kotbo.js"),
);
/// The charts, to load after Chart.js 4.
pub const CHARTS_JS: &str = include_str!("library/charts.js");

/// To give to `with_tera`.
pub fn register(tera: &mut Tera) -> TeraResult<()> {
    tera.register_function("kotbo_icon", icons::icon);
    tera.register_function("kotbo_spark", sparkline::sparkline);
    tera.register_filter("kotbo_json", json);
    tera.add_raw_templates([
        (
            "kotbo/components.html",
            include_str!("library/templates/components.html"),
        ),
        (
            "kotbo/forms.html",
            include_str!("library/templates/forms.html"),
        ),
        (
            "kotbo/feedback.html",
            include_str!("library/templates/feedback.html"),
        ),
        (
            "kotbo/navigation.html",
            include_str!("library/templates/navigation.html"),
        ),
        (
            "kotbo/analytics.html",
            include_str!("library/templates/analytics.html"),
        ),
    ])
}

/// JSON for an HTML attribute: not marked safe, so that Tera escapes it.
fn json(value: &Value, _: Kwargs, _: &State) -> TeraResult<String> {
    serde_json::to_string(value).map_err(|failure| Error::message(failure.to_string()))
}
