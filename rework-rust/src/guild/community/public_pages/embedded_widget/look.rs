//! The colours of the widget: light or dark, with the accent of its site.

pub(super) struct Look<'a> {
    background: &'static str,
    card: &'static str,
    border: &'static str,
    text: &'static str,
    muted: &'static str,
    /// `#rrggbb`, nothing else: it is written in the style of the page.
    accent: &'a str,
}

const STYLE: &str = r#"
  * { box-sizing: border-box; margin: 0; padding: 0; }
  body {
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
    background: @background;
    color: @text;
    padding: 12px;
  }
  .widget {
    background: @card;
    border: 1px solid @border;
    border-radius: 14px;
    padding: 14px 16px;
  }
  .head { display: flex; align-items: center; gap: 10px; margin-bottom: 12px; }
  .icon { width: 28px; height: 28px; border-radius: 8px; object-fit: cover; background: @accent22; }
  .title { font-size: 14px; font-weight: 700; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .badge { margin-left: auto; font-size: 10px; font-weight: 600; color: @accent; background: @accent1a; padding: 2px 8px; border-radius: 999px; }
  .grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px; }
  .stat { padding: 8px 10px; border-radius: 10px; border: 1px solid @border; }
  .val { display: block; font-size: 16px; font-weight: 700; font-variant-numeric: tabular-nums; }
  .lbl { display: block; font-size: 11px; color: @muted; margin-top: 2px; }
  .summary { display: flex; justify-content: space-between; font-size: 12px; font-weight: 600; margin-bottom: 10px; }
  .muted, .empty { color: @muted; font-size: 12px; }
  .chart { display: flex; align-items: flex-end; gap: 4px; height: 78px; }
  .bar-wrap { flex: 1; height: 100%; display: flex; align-items: flex-end; }
  .bar { width: 100%; background: @accent; border-radius: 4px 4px 2px 2px; min-height: 4px; }
  .list { display: flex; flex-direction: column; gap: 6px; }
  .row { display: flex; align-items: center; gap: 8px; font-size: 12px; padding: 4px 0; border-bottom: 1px solid @border; }
  .row:last-child { border-bottom: 0; }
  .rank { font-weight: 700; color: @accent; width: 22px; }
  .name { flex: 1; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .meta { color: @muted; font-variant-numeric: tabular-nums; font-size: 11px; }
"#;

impl<'a> Look<'a> {
    pub(super) fn of(is_light: bool, accent: &'a str) -> Self {
        if is_light {
            Self {
                background: "#ffffff",
                card: "#f8fafc",
                border: "#e2e8f0",
                text: "#0f172a",
                muted: "#64748b",
                accent,
            }
        } else {
            Self {
                background: "#0f1117",
                card: "#161922",
                border: "rgba(255,255,255,0.1)",
                text: "#f8fafc",
                muted: "#94a3b8",
                accent,
            }
        }
    }

    pub(super) fn style(&self) -> String {
        [
            ("@background", self.background),
            ("@card", self.card),
            ("@border", self.border),
            ("@text", self.text),
            ("@muted", self.muted),
            ("@accent", self.accent),
        ]
        .into_iter()
        .fold(STYLE.to_string(), |style, (name, value)| {
            style.replace(name, value)
        })
    }
}
