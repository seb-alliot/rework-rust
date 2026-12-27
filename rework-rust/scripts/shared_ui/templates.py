"""Adapts the library's Tera templates: classes and styles."""

import re

from looks import FIXED, MIXED
from names import Renamer

TERA_TAG = re.compile(r"(\{\{.*?\}\}|\{%.*?%\}|\{#.*?#\})", re.S)
TERA_TEXT = re.compile(r'"[^"]*"')
COMPUTED = re.compile(
    r"(--[\w-]+|width|height|min-height|background|background-color|color|flex|border-radius|display)\s*:"
)


def attribute_end(html: str, start: int) -> int:
    """The closing quote of an attribute whose value may hold Tera tags with quotes."""
    i = start
    while html[i] != '"':
        tag = TERA_TAG.match(html, i)
        i = tag.end() if tag else i + 1
    return i


def without_inline_styles(html: str, problems: list[str]) -> str:
    html = re.sub(r"\{%- if phone %\}<style>.*?</style>\{% endif -%\}\n", "", html, flags=re.S)
    for theirs, ours in MIXED.items():
        html = html.replace(theirs, ours)
    out, last = [], 0
    for match in re.finditer(r'(?<![\w-])style="', html):
        end = attribute_end(html, match.end())
        text = html[match.end() : end]
        if text in FIXED:
            attribute = f'data-kotbo-look="{FIXED[text]}"'
        elif text == "display: none" or ("{{" in text and COMPUTED.match(text)):
            attribute = f'data-kotbo-style="{text}"'
        else:
            problems.append(f"style without a name in looks.py: {text}")
            continue
        out += [html[last : match.start()], attribute]
        last = end + 1
    return "".join(out) + html[last:]


def renamed_tag(tag: str, renamer: Renamer) -> str:
    if tag.startswith("{#"):
        return tag
    # The one parameter whose value by default is a class of a single plain word.
    tag = tag.replace('"btn btn-tonal"', '"kotbo-btn kotbo-btn-tonal"')
    return TERA_TEXT.sub(lambda text: renamer.string(text[0]), tag)


def with_our_classes(html: str, renamer: Renamer) -> str:
    out, last = [], 0

    def outside(text: str) -> str:
        return TERA_TAG.sub(lambda tag: renamed_tag(tag[0], renamer), text)

    for match in re.finditer(r'(?<![\w-])class="', html):
        if match.start() < last:
            continue
        end = attribute_end(html, match.end())
        parts = TERA_TAG.split(html[match.end() : end])
        value = "".join(
            renamed_tag(part, renamer)
            if part.startswith("{")
            else renamer.class_list(part, i + 1 < len(parts) and parts[i + 1].startswith("{{"))
            for i, part in enumerate(parts)
        )
        out += [outside(html[last : match.end()]), value]
        last = end
    return "".join(out) + outside(html[last:])


def adapt_template(html: str, renamer: Renamer, problems: list[str]) -> str:
    return with_our_classes(without_inline_styles(html, problems), renamer)
