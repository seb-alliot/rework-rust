"""Finds the texts of a JavaScript file, to rename classes there and nowhere else."""

import re

from names import Renamer

BEFORE_A_REGEX = set("(,=:[!&|?{};\n")


def texts(code: str) -> list[tuple[int, int, bool]]:
    """Each text's start and end; true when a `${…}` follows it."""
    found: list[tuple[int, int, bool]] = []

    def read(i: int, until_brace: bool) -> int:
        depth, last = 0, "\n"
        while i < len(code):
            char = code[i]
            if code.startswith("//", i):
                i = code.find("\n", i)
                if i < 0:
                    return len(code)
                continue
            if code.startswith("/*", i):
                i = code.index("*/", i) + 2
                continue
            if char in "'\"":
                end = i + 1
                while code[end] != char:
                    end += 2 if code[end] == "\\" else 1
                found.append((i + 1, end, False))
                i = end + 1
            elif char == "`":
                i = template(i + 1)
            elif char == "/" and last in BEFORE_A_REGEX:
                i += 1
                in_set = False
                while in_set or code[i] != "/":
                    in_set = (in_set or code[i] == "[") and code[i] != "]"
                    i += 2 if code[i] == "\\" else 1
                i += 1
            else:
                if char == "{":
                    depth += 1
                elif char == "}":
                    if until_brace and depth == 0:
                        return i + 1
                    depth -= 1
                i += 1
            if not char.isspace():
                last = char
        return i

    def template(i: int) -> int:
        start = i
        while code[i] != "`":
            if code[i] == "\\":
                i += 2
            elif code.startswith("${", i):
                found.append((start, i, True))
                i = start = read(i + 2, True)
            else:
                i += 1
        found.append((start, i, False))
        return i + 1

    read(0, False)
    return sorted(found)


def class_places(code: str, found: list[tuple[int, int, bool]]) -> list[tuple[int, int]]:
    """Where a class is expected: `class: …`, `className = …`, `classList.toggle(…)`."""
    bare = list(code)
    for start, end, _ in found:
        bare[start:end] = " " * (end - start)
    bare = "".join(bare)
    places = []
    for match in re.finditer(r"\bclass: |\bclassName = |\bclassList\.\w+\(", bare):
        depth, i = 0, match.end()
        while depth > 0 or bare[i] not in ",;)}":
            depth += (bare[i] in "([{") - (bare[i] in ")]}")
            i += 1
        # `classList.remove('start', 'end')`: every argument counts.
        if match[0].endswith("("):
            while depth >= 0:
                depth += (bare[i] in "([{") - (bare[i] in ")]}")
                i += 1
        places.append((match.end(), i))
    return places


def adapt_script(code: str, renamer: Renamer) -> str:
    # `setAttribute('style', …)` is refused as `style="…"` is.
    code = re.sub(r"\bstyle: (?=[`'])", "'data-kotbo-style': ", code)
    found = texts(code)
    places = class_places(code, found)
    out, last = [], 0
    for start, end, open_ended in found:
        text = code[start:end]
        in_class = any(a <= start and end <= b for a, b in places)
        rename = renamer.class_list if in_class else renamer.string
        out += [code[last:start], rename(text, open_ended)]
        last = end
    return "".join(out) + code[last:]
