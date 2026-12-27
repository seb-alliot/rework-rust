//! Mini-courbe SVG, même tracé que `Sparkline.svelte`.
use runique::tera::{Kwargs, State, TeraResult, Value};

const PAD: f64 = 1.5;

/// `kotbo_spark(values=[1, 4, 2])`. Moins de deux valeurs : rien à tracer.
pub fn sparkline(kwargs: Kwargs, _: &State) -> TeraResult<Value> {
    let values = kwargs.must_get::<Vec<f64>>("values")?;
    let color = kwargs
        .get::<String>("color")?
        .unwrap_or_else(|| "var(--series-1)".into());
    let width = kwargs.get::<u32>("width")?.unwrap_or(72);
    let height = kwargs.get::<u32>("height")?.unwrap_or(22);
    if values.len() < 2 {
        return Ok(Value::safe_string(""));
    }
    // La couleur finit dans un attribut : on n'accepte que la syntaxe d'une couleur CSS.
    if !color
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "#(),.%- ".contains(c))
    {
        return Err(runique::tera::Error::message(
            "kotbo_spark : couleur invalide",
        ));
    }

    let max = values.iter().copied().fold(f64::MIN, f64::max);
    let min = values.iter().copied().fold(0.0, f64::min);
    let span = if max > min { max - min } else { 1.0 };
    let (w, h) = (f64::from(width), f64::from(height));
    let step = (w - PAD * 2.0) / (values.len() - 1) as f64;
    let points: Vec<String> = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = PAD + i as f64 * step;
            let y = h - PAD - (v - min) / span * (h - PAD * 2.0);
            format!("{x:.1},{y:.1}")
        })
        .collect();

    Ok(Value::safe_string(&format!(
        r#"<svg class="kotbo-sparkline" viewBox="0 0 {width} {height}" width="{width}" height="{height}" aria-hidden="true" focusable="false"><path d="M{PAD},{height} L{area} L{end},{height} Z" data-kotbo-style="fill: {color};" fill-opacity="0.12"/><polyline points="{line}" data-kotbo-style="stroke: {color};" fill="none" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round"/></svg>"#,
        area = points.join(" L"),
        end = w - PAD,
        line = points.join(" "),
    )))
}
