"""What our pages need of the library's components and they don't take: parameters added to
the templates and scripts, before the classes are renamed.

Each change is a text of the library and what replaces it. One that is no longer there
exactly once stops the adaptation: the library changed, or now has the parameter itself.
"""

import re

# `disabled={false}` among the free attributes would still disable.
FLAGS = '["autofocus", "checked", "disabled", "formnovalidate", "hidden", "multiple", "readonly", "required"]'
FREE_ATTRIBUTES = re.compile(
    r"(\{%-? for key, (\w+) in attrs %\})( \{\{ key \| replace\(from=\"_\", to=\"-\"\) \}\}=\"\{\{ \2 \}\}\")\{% endfor %\}"
)

FORM = '{% if form %} form="{{ form }}"{% endif %}'
DESCRIBED = '{% if error or hint %} aria-describedby="{{ uid }}-desc"{% endif %}'
ERROR_OR_HINT = """
  {%- if error %}<p id="{{ uid }}-desc" class="field-error">{{ error }}</p>{% elif hint %}<p id="{{ uid }}-desc" class="field-hint">{{ hint }}</p>{% endif %}"""
ATTRIBUTES = '{% for key, value in attrs %} {{ key | replace(from="_", to="-") }}="{{ value }}"{% endfor %}'
SELECT_ATTRIBUTES = ATTRIBUTES.replace("value", "val")
CHOICE_FIELD = '<input type="hidden"{% if name %} name="{{ name }}"{% endif %} value="{{ value }}">'

# By component: its new parameters, then its changes.
TEMPLATES = {
    # `icon_only`: with `aria_label`, and no body.
    "kotbo.button": (
        "icon_only: bool = false",
        [
            ("{{ body }}", "{% if body is defined %}{{ body }}{% endif %}"),
            ('{% if size == "sm" %} btn-sm{% endif %}', '{% if size == "sm" %} btn-sm{% endif %}{% if icon_only %} btn-icon{% endif %}'),
        ],
    ),
    # `actions`: what `set actions` captured, as for `settings_group`. `level`: that of its title.
    "kotbo.section_card": (
        'id: string = "", actions: string = "", level: integer = 3',
        [
            ('<h3 class="kotbo-section-card__title">{{ title }}</h3>', '<h{{ level }} class="kotbo-section-card__title">{{ title }}</h{{ level }}>'),
            ("<section class", '<section{% if id %} id="{{ id }}"{% endif %} class'),
            ("{%- if title %}", "{%- if title or actions | trim %}"),
            ("    </div></div>\n", '    </div></div>{% if actions | trim %}<div class="kotbo-section-card__actions">{{ actions }}</div>{% endif %}\n'),
        ],
    ),
    "kotbo.input": (
        'id: string = ""',
        [
            ('<div class="field{%', '{%- set uid = id or name -%}\n<div class="field{%'),
            ('for="{{ name }}"', 'for="{{ uid }}"'),
            ('<input id="{{ name }}"', '<input id="{{ uid }}"'),
            ('aria-describedby="{{ name }}-desc"', 'aria-describedby="{{ uid }}-desc"'),
            ('<p id="{{ name }}-desc" class="field-error"', '<p id="{{ uid }}-desc" class="field-error"'),
            ('<p id="{{ name }}-desc" class="field-hint"', '<p id="{{ uid }}-desc" class="field-hint"'),
        ],
    ),
    "kotbo.textarea": (
        'id: string = "", hint: string = "", error: string = "", required: bool = false, ...attrs',
        [
            ('<div class="field">', '{%- set uid = id or name -%}\n<div class="field{% if error %} field--invalid{% endif %}">'),
            ('for="{{ name }}"', 'for="{{ uid }}"'),
            ("{{ label }}</label>", '{{ label }}{% if required %}<span class="field-required" aria-hidden="true"> *</span>{% endif %}</label>'),
            ('<textarea id="{{ name }}"', '<textarea id="{{ uid }}"'),
            ('class="input">', 'class="input"{% if required %} required{% endif %}{% if error %} aria-invalid="true"{% endif %}' + DESCRIBED + SELECT_ATTRIBUTES + ">"),
            ("</textarea>", "</textarea>" + ERROR_OR_HINT),
        ],
    ),
    "kotbo.select": (
        'id: string = "", hint: string = "", error: string = "", required: bool = false, ...attrs',
        [
            ('<div class="field">', '{%- set uid = id or name -%}\n<div class="field{% if error %} field--invalid{% endif %}">'),
            ('for="{{ name }}"', 'for="{{ uid }}"'),
            ("{{ label }}</label>", '{{ label }}{% if required %}<span class="field-required" aria-hidden="true"> *</span>{% endif %}</label>'),
            ('<select id="{{ name }}"', '<select id="{{ uid }}"'),
            ('custom-select">', 'custom-select"{% if required %} required{% endif %}{% if error %} aria-invalid="true"{% endif %}' + DESCRIBED + SELECT_ATTRIBUTES + ">"),
            ("</select>", "</select>" + ERROR_OR_HINT),
        ],
    ),
    "kotbo.toggle": (
        'id: string = "", form: string = "", described_by: string = ""',
        [
            ('<button type="button"', '<button type="button"{% if id %} id="{{ id }}"{% endif %}{% if described_by %} aria-describedby="{{ described_by }}"{% endif %}'),
            ('value="{{ checked }}">', 'value="{{ checked }}"' + FORM + "{% if disabled %} disabled{% endif %}>"),
        ],
    ),
    "kotbo.badge": (
        'icon: string = ""',
        [("{{ label }}", "{% if icon %}{{ kotbo_icon(name=icon, size=12) }}{% endif %}{{ label }}")],
    ),
    "kotbo.callout": (
        'actions: string = ""',
        [("{{ body }}</div>", '{{ body }}</div>\n    {%- if actions | trim %}<div class="callout__actions">{{ actions }}</div>{% endif %}')],
    ),
    "kotbo.stat_tile": (
        'tone: string = "neutral"',
        [('class="kotbo-stat-tile__icon"', 'class="kotbo-stat-tile__icon kotbo-stat-tile__icon--{{ tone }}"')],
    ),
    # Its button goes between its tags.
    "kotbo.empty_state": (
        "",
        [("{{ description }}</p>{% endif %}", '{{ description }}</p>{% endif %}\n  {%- if body is defined and body | trim %}<div class="kotbo-empty__action">{{ body }}</div>{% endif %}')],
    ),
    # `closes_to`: it opens with the page, whose address becomes this one once it is closed
    # (`page_modals.js`).
    "kotbo.modal": (
        'description: string = "", footer: string = "", closes_to: string = ""',
        [
            ('role="presentation" hidden>', 'role="presentation"{% if closes_to %} data-kotbo-closes-to="{{ closes_to }}"{% endif %} hidden>'),
            ('tabindex="-1"', '{% if description %} aria-describedby="{{ id }}-description"{% endif %} tabindex="-1"'),
            ("{{ title }}</h3>", '{{ title }}</h3>{% if description %}<p id="{{ id }}-description" class="kotbo-modal__subtitle">{{ description }}</p>{% endif %}'),
            ("{{ body }}</div>", '{{ body }}</div>\n    {%- if footer | trim %}<footer class="kotbo-modal__footer">{{ footer }}</footer>{% endif %}'),
        ],
    ),
    "kotbo.segmented": ('form: string = ""', [(CHOICE_FIELD, CHOICE_FIELD[:-1] + FORM + ">")]),
    "kotbo.filter_pills": ('form: string = ""', [(CHOICE_FIELD, CHOICE_FIELD[:-1] + FORM + ">")]),
    "kotbo.color_picker": (
        'form: string = ""',
        [('name="{{ name }}" value="{{ value }}"', 'name="{{ name }}" value="{{ value }}"' + FORM)],
    ),
    # `options_from`: the shared list its options come from (`shared_options.js`); only the
    # picked one is then written here.
    "kotbo.searchable_select": (
        'form: string = "", options_from: string = ""',
        [
            ("data-kotbo-sselect data", '{% if options_from %} data-kotbo-options-from="{{ options_from }}" data-kotbo-show-id="{{ show_id }}"{% endif %} data-kotbo-sselect data'),
            ("      {%- for option in options %}\n", "      {%- for option in options %}{% if not options_from or option.id == value %}\n"),
            ("      </button>\n      {%- endfor %}", "      </button>\n      {%- endif %}{% endfor %}"),
            ('name="{{ name }}" value="{{ value }}"', 'name="{{ name }}" value="{{ value }}"' + FORM),
        ],
    ),
    # `most`: how many at most, `full` being what to say then.
    "kotbo.multi_select": (
        'form: string = "", options_from: string = "", most: integer = 0, full: string = ""',
        [
            (
                "data-kotbo-mselect data",
                '{% if form %} data-kotbo-form="{{ form }}"{% endif %}{% if most %} data-kotbo-most="{{ most }}" data-kotbo-full="{{ full }}"{% endif %}'
                '{% if options_from %} data-kotbo-options-from="{{ options_from }}" data-kotbo-show-id="{{ show_id }}"{% endif %} data-kotbo-mselect data',
            ),
            ("      {%- for option in options %}\n        <div", "      {%- for option in options %}{% if not options_from or option.id in values %}\n        <div"),
            ("</div>\n      {%- endfor %}", "</div>\n      {%- endif %}{% endfor %}"),
            ('name="{{ name }}" value="{{ item }}"', 'name="{{ name }}" value="{{ item }}"' + FORM),
        ],
    ),
    # An item without `href` may hold `type` and `attrs`, its other attributes:
    # `{"form": "remove", "data-confirms": "…"}`.
    "kotbo.menu": (
        "",
        [
            (
                '<button type="button" data-kotbo-value="{% if item.value is defined %}{{ item.value }}{% else %}{{ item.label }}{% endif %}"',
                '<button type="{{ item.type | default(value="button") }}" data-kotbo-value="{% if item.value is defined %}{{ item.value }}{% else %}{{ item.label }}{% endif %}"'
                '{% if item.attrs is defined %}{% for key, val in item.attrs %} {{ key }}="{{ val }}"{% endfor %}{% endif %}',
            )
        ],
    ),
}

# The hidden fields `multi_select` writes, and its limit.
SCRIPTS = {
    "forms": [
        (
            "h('input', { type: 'hidden', name: m.root.dataset.kotboName, value: v })",
            "h('input', { type: 'hidden', name: m.root.dataset.kotboName, value: v, form: m.root.dataset.kotboForm })",
        ),
        (
            "    const values = msValues(m);\n    m.input.value = '';\n",
            "    const values = msValues(m);\n"
            "    const most = Number(m.root.dataset.kotboMost);\n"
            "    if (most && values.length >= most && !values.includes(id)) {\n"
            "      show(m.list, false);\n"
            "      show(m.empty, true);\n"
            "      m.empty.textContent = m.root.dataset.kotboFull;\n"
            "      return;\n"
            "    }\n"
            "    m.input.value = '';\n",
        ),
    ],
}

# The library has no `primary` badge. What is wide in a card scrolls there, instead of
# widening the page.
STYLES = """.badge-primary {
  background: color-mix(in srgb, var(--primary-color) 12%, transparent);
  color: var(--on-primary-container-color);
}
.badge { white-space: nowrap; }
.section-card, .section-card-flush { min-width: 0; }
"""


def replaced(text: str, changes: list[tuple[str, str]], where: str, problems: list[str]) -> str:
    for theirs, ours in changes:
        if text.count(theirs) != 1:
            problems.append(f"{where}: found {text.count(theirs)} times instead of once: {theirs}")
        text = text.replace(theirs, ours, 1)
    return text


def with_our_parameters(html: str, seen: set[str], problems: list[str]) -> str:
    def component(match: re.Match) -> str:
        name, taken, body = match[1], match[2], match[3]
        if name not in TEMPLATES:
            return match[0]
        seen.add(name)
        added, changes = TEMPLATES[name]
        already = set(re.findall(r"(\w+)(?=:| =)", taken)) & set(re.findall(r"(\w+): ", added))
        if already:
            problems.append(f"{name} now takes {', '.join(sorted(already))} itself")
        if added:
            free = ", ...attrs"
            taken = f"{taken.removesuffix(free)}, {added}{free if taken.endswith(free) else ''}"
        body = replaced(body, changes, name, problems)
        return f"{{% component {name}({taken}) -%}}{body}{{%- endcomponent {name} %}}"

    html = COMPONENT.sub(component, html)
    return FREE_ATTRIBUTES.sub(
        lambda loop: f"{loop[1]}{{% if not (key in {FLAGS} and {loop[2]} == false) %}}{loop[3]}{{% endif %}}{{% endfor %}}",
        html,
    )


COMPONENT = re.compile(r"\{% component ([\w.]+)\((.*?)\) -%\}(.*?)\{%- endcomponent \1 %\}", re.S)
