"""The library's `style="…"`, which our CSP refuses, one by one.

What never changes goes to the stylesheet, under a name (`data-kotbo-look="…"`); what the
template computes goes to `data-kotbo-style="…"`, applied by `inline_styles.js`.
"""

# The styles that never change: their text in the library, and their name.
FIXED = {
    "display: contents": "no-box",
    "flex: none": "never-shrinks",
    "margin: 0": "no-margin",
    "margin: 0.25rem 0 0": "small-top-margin",
    "border-radius: 50%": "round",
    "flex-wrap: wrap": "wraps",
    "margin-left: auto": "pushed-right",
    "text-decoration: none": "plain-link",
    "object-fit: cover": "covers",
    "flex-direction: row; background: none": "bottom-sheet",
    "height: calc(100dvh - 2.5rem)": "tall-sheet",
    "border: 0; padding: 0; background: none": "bare-button",
    "position: static; z-index: auto; align-items: stretch; justify-content: flex-start": "sheet-in-page",
    "max-width: 100%; overflow: hidden; text-overflow: ellipsis": "ellipsis",
    "position: absolute; left: 0.875rem; display: flex; color: var(--ms-muted); pointer-events: none": "field-icon",
    "position: relative; display: block; border-radius: 22%": "mark-image",
    "position: absolute; inset: -35%; border-radius: 9999px; background: radial-gradient(circle, color-mix(in srgb, var(--primary-color) 45%, transparent) 0%, transparent 70%); opacity: 0.55": "mark-halo",
    "margin: 0; padding: 0; width: min(35rem, calc(100vw - 1rem)); max-height: calc(100vh - 1rem); overflow: auto; border: 1px solid var(--color-outline-variant); border-radius: 1rem; background: var(--color-surface-container-lowest); box-shadow: 0 12px 28px -6px rgba(0, 0, 0, 0.2);": "floating-panel",
}

# The styles partly computed: their exact text in the library, and what replaces it.
MIXED = {
    'style="{{ <kotbo.mobile_vars/> }}"': 'data-kotbo-look="phone-colors"',
    'style="{{ vars }}"': 'data-kotbo-look="phone-colors"',
    'style="text-decoration: none{% if hidden %}; display: none{% endif %}"': 'data-kotbo-look="plain-link"{% if hidden %} data-kotbo-style="display: none"{% endif %}',
    'style="position: relative; display: {% if stretch %}grid; width: 100%; grid-auto-columns: minmax(0, 1fr){% else %}inline-grid; grid-auto-columns: 1fr{% endif %}; gap: 0"': 'data-kotbo-look="sliding{% if stretch %}-stretched{% endif %}"',
    'style="position: absolute; inset: 0; grid-column: 1 / 2; grid-row: 1 / 2; min-height: 0; padding: 0; transition: transform 0.36s cubic-bezier(0.3, 1.35, 0.5, 1); transform: translateX(': 'data-kotbo-look="sliding-thumb" data-kotbo-style="transform: translateX(',
    'style="grid-column: {{ loop.index }}; grid-row: 1; position: relative; min-width: 0; background: transparent; box-shadow: none{% if stacked %}; flex-direction: column; gap: 0.125rem; padding-block: 0.375rem; line-height: 1.15{% endif %}"': 'data-kotbo-look="sliding-option{% if stacked %}-stacked{% endif %}" data-kotbo-style="grid-column: {{ loop.index }}"',
    'style="max-width: 100%; overflow: hidden; text-overflow: ellipsis; font-size: 0.6875rem; font-weight: 500; color: {% if option.now is defined and option.now %}var(--primary-color){% else %}var(--on-surface-variant){% endif %}"': 'data-kotbo-look="sliding-note{% if option.now is defined and option.now %}-now{% endif %}"',
    'style="width: 5px; height: 5px; border-radius: 9999px{% if option.dot %}; background: currentColor{% endif %}"': 'data-kotbo-look="sliding-dot{% if option.dot %}-on{% endif %}"',
    'style="position: relative; display: inline-flex; width: {{ size }}px; height: {{ size }}px; flex: none"': 'data-kotbo-look="mark" data-kotbo-style="width: {{ size }}px; height: {{ size }}px"',
}

# The fixed part of the above. `phone-colors` is written from `kotbo.mobile_vars`.
ELLIPSIS = "max-width: 100%; overflow: hidden; text-overflow: ellipsis"
OPTION = "grid-row: 1; position: relative; min-width: 0; background: transparent; box-shadow: none"
NOTE = ELLIPSIS + "; font-size: 0.6875rem; font-weight: 500"
DOT = "width: 5px; height: 5px; border-radius: 9999px"
MIXED_RULES = {
    "sliding": "position: relative; display: inline-grid; grid-auto-columns: 1fr; gap: 0",
    "sliding-stretched": "position: relative; display: grid; width: 100%; grid-auto-columns: minmax(0, 1fr); gap: 0",
    "sliding-thumb": "position: absolute; inset: 0; grid-column: 1 / 2; grid-row: 1 / 2; min-height: 0; padding: 0; transition: transform 0.36s cubic-bezier(0.3, 1.35, 0.5, 1)",
    "sliding-option": OPTION,
    "sliding-option-stacked": OPTION + "; flex-direction: column; gap: 0.125rem; padding-block: 0.375rem; line-height: 1.15",
    "sliding-note": NOTE + "; color: var(--on-surface-variant)",
    "sliding-note-now": NOTE + "; color: var(--primary-color)",
    "sliding-dot": DOT,
    "sliding-dot-on": DOT + "; background: currentColor",
    "mark": "position: relative; display: inline-flex; flex: none",
}

# The `<style>` that `kotbo.shell` writes with its phone frame.
PHONE_FRAME = """.kotbo-phone { display: none; }
@media (max-width: 767px) {
  .kotbo-phone { display: contents; }
  .dash-shell--mobile > .dash-sidebar, .dash-shell--mobile .dash-topbar, .dash-shell--mobile > .dash-tabbar { display: none; }
  .dash-shell--mobile .dash-main { padding-top: 1rem; padding-bottom: calc(4.25rem + env(safe-area-inset-bottom, 0px)); }
}
"""


def stylesheet(phone_colors: str) -> str:
    rules = {name: text for text, name in FIXED.items()} | MIXED_RULES
    rules["phone-colors"] = phone_colors
    lines = [
        "\n/* The library's `style` attributes, which the CSP refuses. The selector is repeated to",
        "   win over its classes as an attribute did, and a script's `node.style` still wins. */",
    ]
    for name, text in rules.items():
        selector = f'[data-kotbo-look="{name}"]' * 3
        lines.append(f"{selector} {{ {text.strip().rstrip(';')}; }}")
    lines += [
        "/* Until `inline_styles.js` has read them. */",
        '[data-kotbo-style*="display: none"] { display: none !important; }',
        "svg[data-kotbo-icon] { flex-shrink: 0; }",
    ]
    return "\n".join(lines) + "\n"
