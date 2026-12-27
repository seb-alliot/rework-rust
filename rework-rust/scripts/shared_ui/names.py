"""Gives the library's classes our prefix, in its stylesheet, templates and scripts.

89 of its 632 classes are also ours (`.btn`, `.section-card`, `.sheet`…) with other rules:
`btn` becomes `kotbo-btn`, and what already starts with `kotbo-` keeps its name.
"""

import re

PREFIX = "kotbo-"
# Set on <html> by our theme.
NOT_THEIRS = {"dark", "light"}
WORD = re.compile(r"(?<![\w-])[a-zA-Z_][\w-]*")


def class_names(css: str) -> set[str]:
    css = re.sub(r"/\*.*?\*/", "", css, flags=re.S)
    selectors = " ".join(re.findall(r"([^{};]+)\{", css))
    return set(re.findall(r"\.([a-zA-Z_][\w-]*)", selectors)) - NOT_THEIRS


class Renamer:
    def __init__(self, names: set[str]):
        self.names = names
        # A name of one plain word ("field", "now") is only a class where a class is
        # expected; the others can't be mistaken for anything else.
        self.clear_names = {name for name in names if "-" in name or "_" in name}
        self.unknown: set[str] = set()

    def renamed(self, name: str) -> str:
        return name if name.startswith(PREFIX) else PREFIX + name

    def class_list(self, text: str, open_ended: bool = False) -> str:
        """The value of a `class`; `open_ended`: a computed end follows (`badge-{{ … }}`)."""

        def swap(word: re.Match) -> str:
            name = word[0]
            if name in self.names:
                return self.renamed(name)
            is_start = open_ended and word.end() == len(text) and name.endswith("-")
            if is_start and any(known.startswith(name) for known in self.names):
                return self.renamed(name)
            self.unknown.add(name)
            return name

        return WORD.sub(swap, text)

    def string(self, text: str, open_ended: bool = False) -> str:
        """Any other text: a selector, or a clear name. Ids (`#name`) stay."""

        def swap(word: re.Match) -> str:
            name, before = word[0], text[word.start() - 1 : word.start()]
            if before == "#":
                return name
            if name in self.clear_names or (before == "." and name in self.names):
                return self.renamed(name)
            is_start = open_ended and word.end() == len(text) and name.endswith("--")
            if is_start and any(known.startswith(name) for known in self.names):
                return self.renamed(name)
            return name

        return WORD.sub(swap, text)

    def stylesheet(self, css: str) -> str:
        def selector(match: re.Match) -> str:
            if match[0].lstrip().startswith("@"):
                return match[0]
            return re.sub(
                r"\.([a-zA-Z_][\w-]*)",
                lambda name: "." + self.renamed(name[1]) if name[1] in self.names else name[0],
                match[0],
            )

        # Comments are kept out of the way: they may hold braces and dots.
        parts = re.split(r"(/\*.*?\*/)", css, flags=re.S)
        return "".join(
            part if part.startswith("/*") else re.sub(r"[^{};]+(?=\{)", selector, part)
            for part in parts
        )
