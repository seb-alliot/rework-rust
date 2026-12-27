#!/usr/bin/env python3
"""Writes `src/shared_ui/library/` from `kotbo-ui`, the components Kotbo's projects share.

    python3 scripts/shared_ui/adapt.py <folder of a clone of Kotbo-Bot/kotbo-ui>

To run again whenever the library changes; `library/` is never edited by hand. The copy
only differs by what our pages need: no inline style (CSP), its own class names, its texts
in the language of the page (`texts.py`), and some more parameters (`parameters.py`).
Stops, writing nothing, on anything it doesn't know how to adapt.
"""

import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import parameters
import texts
from looks import PHONE_FRAME, stylesheet
from names import Renamer, class_names
from scripts import adapt_script
from templates import adapt_template

PROJECT = Path(__file__).resolve().parents[2]
CRATE = PROJECT / "src" / "shared_ui"
# Our themes only change the variables on the right.
FOLLOW_OUR_THEMES = {"--background": "var(--surface)", "--on-background": "var(--on-surface)"}
SCRIPTS = ["kotbo", "forms", "feedback", "navigation", "analytics"]


def their_stylesheet(tera: Path) -> str:
    """Their `build.rs` puts the stylesheet together from the Svelte sources."""
    with tempfile.TemporaryDirectory() as folder:
        program = Path(folder) / "build"
        subprocess.run(["rustc", "--edition", "2021", "-o", program, "build.rs"], cwd=tera, check=True)
        environment = {**os.environ, "OUT_DIR": folder}
        subprocess.run([program], cwd=tera, env=environment, check=True, stdout=subprocess.DEVNULL)
        return (Path(folder) / "kotbo.css").read_text()


def without_our_rules(css: str) -> str:
    """Drops what `static/css/shared/base.css` already says, for every page: the reset, the
    focus ring and the colors. Only the variables we don't have stay."""
    base = (PROJECT / "static/css/shared/base.css").read_text()
    ours = set(re.findall(r"(--[\w-]+)\s*:", base))
    start = css.index(".sr-only {")
    tokens = re.sub(r"/\*.*?\*/", "", css[:start], flags=re.S)
    tokens = tokens[: tokens.index("@media (prefers-color-scheme")]
    for name, value in FOLLOW_OUR_THEMES.items():
        tokens = re.sub(rf"(?<=\s){name}: [^;]+;", f"{name}: {value};", tokens)
    kept = []
    for selector, body in re.findall(r"(:root[^{]*)\{([^}]*)\}", tokens):
        missing = [
            f"  {line.strip()};"
            for line in body.split(";")
            if line.strip() and line.split(":")[0].strip() not in ours
        ]
        kept.append(f"{selector.strip()} {{\n" + "\n".join(missing) + "\n}\n")
    rest, dropped = re.subn(r"/\* Anneau de focus.*?\n\}\n", "", css[start:], count=1, flags=re.S)
    assert dropped == 1 and len(kept) == 2, "the head of the stylesheet changed"
    return "\n".join(kept) + "\n" + rest


def our_script(tera: Path, name: str, problems: list[str]) -> str:
    """One of their scripts, with our parameters and the texts its template gives it."""
    code = (tera / "static" / f"{name}.js").read_text()
    changes = parameters.SCRIPTS.get(name, []) + texts.SCRIPTS.get(name, [])
    code = parameters.replaced(code, changes, f"{name}.js", problems)
    return re.sub(r"  const DRP_LABELS = \{.*?\n  \};\n\n", "", code, flags=re.S)


def main() -> None:
    tera = Path(sys.argv[1]).resolve() / "tera"
    problems: list[str] = []
    css = their_stylesheet(tera) + parameters.STYLES
    renamer = Renamer(class_names(css + PHONE_FRAME))
    files: dict[str, str] = {}

    adapted: set[str] = set()
    for path in sorted((tera / "templates").glob("*.html")):
        html = parameters.with_our_parameters(path.read_text(), adapted, problems)
        html = adapt_template(html, renamer, problems)
        files[f"templates/{path.name}"] = texts.with_our_texts(html, adapted, problems)
    known = parameters.TEMPLATES.keys() | texts.SENTENCES.keys()
    problems += [f"{name}: no longer in the library" for name in sorted(known - adapted)]
    problems += texts.missing_keys(PROJECT / "locales")
    colors = re.search(r"kotbo\.mobile_vars\(\) -%\}\n(.*?)\n\{%-", files["templates/navigation.html"], re.S)
    css = without_our_rules(css) + "\n" + PHONE_FRAME
    files["kotbo.css"] = renamer.stylesheet(css) + stylesheet(colors[1])

    sources = [our_script(tera, name, problems) for name in SCRIPTS]
    files["kotbo.js"] = "\n".join(adapt_script(source, renamer) for source in sources)
    files["charts.js"] = adapt_script((tera / "static/charts.js").read_text(), renamer)

    icons = (tera / "static/icons.json").read_text()
    files["icons.json"] = icons.replace(r'style=\"flex-shrink:0;\"', "data-kotbo-icon")
    json.loads(files["icons.json"])
    files["icons.LICENSE"] = (tera / "static/icons.LICENSE").read_text()
    files["LICENSE"] = (tera.parent / "LICENSE").read_text()
    files["icons.rs"] = (tera / "src/icons.rs").read_text().replace("../static/icons.json", "icons.json")
    files["sparkline.rs"] = (tera / "src/sparkline.rs").read_text()
    files["sparkline.rs"] = files["sparkline.rs"].replace(' style="', ' data-kotbo-style="').replace(
        'class="sparkline"', 'class="kotbo-sparkline"'
    )
    for name in ("icons.rs", "sparkline.rs"):
        files[name] = re.sub(r"\btera::", "runique::tera::", files[name]).replace(
            "use serde_json::", "use runique::prelude::serde_json::{self, "
        ).replace("{self, Value as Json;", "{self, Value as Json};")

    for name, content in files.items():
        if name.endswith((".html", ".json", ".rs", ".js")):
            for left in re.findall(r"""(?<![\w-])style=\\?"[^"]*|<style|\bstyle: [`']""", content):
                problems.append(f"{name}: still an inline style: {left}")
    if problems:
        sys.exit("\n".join(problems))

    for name, content in files.items():
        path = CRATE / "library" / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content)
    # As the CI checks it, whatever the renaming did to the length of the lines.
    written = [CRATE / "library" / name for name in files if name.endswith(".rs")]
    subprocess.run(["rustfmt", "--edition", "2024", *written], check=True)
    print(f"{len(files)} files written, {len(renamer.names)} classes")
    print("classes the library's own stylesheet doesn't have:", " ".join(sorted(renamer.unknown)))


if __name__ == "__main__":
    main()
