"""The library's texts, written in French in its code, as those of our `dashboard.json`.

`kotbo_text(key="…")` gives one in the language of the page (`src/shared_ui/texts.rs`).
A page may still give its own through the component's parameter. A text this file doesn't
know stops the adaptation.
"""

import json
import re

from parameters import COMPONENT, replaced

# What the library writes, and the key of `locales/{fr,en}/dashboard.json` that says it.
KEYS = {
    "Actualiser": "common_refresh",
    "Affichage": "anx_view_label",
    "Ajouter un événement": "kui_add_event",
    "Annuler": "common_cancel",
    "Aperçu": "fcp_preview",
    "Appliquer": "an_apply",
    "Aucun résultat": "e6_searchable_select_no_results",
    "Aucun résultat pour « {query} »": "sidebar_no_results",
    "Aucun événement sur cette période.": "kui_no_event",
    "Aucune": "fcp_none",
    "Aucune donnée pour cette période.": "an_eng_no_data_period",
    "Aujourd'hui": "cal_today",
    "Barres": "anx_view_bar",
    "Chargement…": "common_loading",
    "Choisir une couleur": "fcp_title",
    "Classement indisponible sur ce filtre.": "kui_no_ranking",
    "Code hexadécimal": "fcp_hex",
    "Cohorte": "kui_cohort",
    "Confirmation requise": "d7_confirm_required",
    "Confirmer": "common_confirm",
    "Conséquences de cette action": "kui_consequences",
    "Courbe": "anx_view_line",
    "Créer « {name} »": "searchable_select_create",
    "Effacer": "common_clear",
    "Effectif": "d1_sa_headcount",
    "Enregistrement…": "ste_saving",
    "Enregistrer": "common_save",
    "Exporter": "an_export_button",
    "Fermer": "common_close",
    "Fil d'Ariane": "a11y_breadcrumbs",
    "Fourchette": "kui_range",
    "Journée": "cal_all_day",
    "L'action a échoué.": "e1_tickets_action_failed",
    "Libellé": "ste_cfg_stat_label",
    "Lissage": "anx_opt_smooth",
    "Mesures clés": "kui_key_figures",
    "Mode d'affichage": "anx_view_label",
    "Modifications non enregistrées": "at_unsaved",
    "Montant maximal": "kui_amount_max",
    "Montant minimal": "kui_amount_min",
    "Moyenne": "anx_fact_average",
    "Nom": "anx_alert_f_name",
    "Palette rapide": "fcp_presets",
    "Pipette": "fcp_eyedropper",
    "Précédent": "anx_top_prev_page",
    "Prévision": "anx_opt_forecast",
    "Période": "anx_table_period",
    "Période préc.": "anx_table_previous",
    "Période précédente": "anx_ask_before",
    "Période suivante": "kui_next_period",
    "Rechercher…": "csf_search_ph",
    "Redimensionner la feuille": "fiche_resize",
    "Repères": "anx_markers_title",
    "Retirer {name}": "d4_remove_item",
    "Réinitialiser": "common_reset",
    "S": "kui_week_letter",
    "Saisis": "d7_type_to_confirm_pre",
    "Saturation et luminosité": "fcp_pad",
    "Suivant": "anx_top_next_page",
    "Tableau": "anx_view_table",
    "Teinte": "fcp_hue",
    "Tout est sélectionné": "e6_multi_select_all_selected",
    "Tout voir": "anx_top_see_all",
    "Valeur": "anx_top_value",
    "Vue": "kui_view",
    "+ {n} de plus": "cal_more",
    "pour confirmer": "d7_type_to_confirm_post",
    "vs période d'avant": "anx_delta_vs_previous",
    "Écart avec la période précédente": "anx_hm_change",
}

# Neither French nor English.
SAME_EVERYWHERE = {"#FFFFFF", "Kotbo", "btn btn-tonal", "(T)"}

# The frame of the pages: ours (`templates/layouts/dashboard.html`) says it with its own texts.
NOT_CALLED = {
    "kotbo.shell", "kotbo.shell_item", "kotbo.mobile_vars", "kotbo.mobile_topbar",
    "kotbo.mobile_entry", "kotbo.mobile_row", "kotbo.mobile_dock",
}  # fmt: skip


def say(key: str, values: str = "") -> str:
    return f'kotbo_text(key="{key}"{values})'


def as_map(keys: dict[str, str]) -> str:
    return "{" + ", ".join(f'"{name}": {say(key)}' for name, key in keys.items()) + "}"


DATE_PICKER = {
    name: f"drp_{name}"
    for name in (
        "title presets today yesterday last_7 last_30 this_month last_month start end pick_range"
        " prev_month next_month prev_year next_year prev_years next_years choose_month choose_year"
    ).split()
} | {"day": "drp_days_one", "days": "drp_days_other", "cancel": "common_cancel", "apply": "an_apply"}

CHART_CARD = {
    "previous": "anx_ask_before",
    "smoothed": "anx_series_smoothed",
    "forecast": "anx_series_forecast",
    "period": "anx_table_period",
    "total": "anx_fact_total",
    "average": "anx_fact_average",
    "peak": "anx_fact_peak",
    "lowest": "anx_fact_min",
    "trend": "anx_col_trend",
    "since_start": "anx_trend_vs_start",
    "new": "anx_delta_new",
    "no_forecast": "kui_no_forecast",
}

MONTHS = '{%- set months = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."] -%}\n'
LOCALE = '"locale": locale'
OUR_LOCALE = '"locale": locale or kotbo_lang()'
PERCENT = '{{ kotbo_text(key="percent", n=written) }}'

# The numbers, the dates and the sentences made of several parts.
SENTENCES = {
    "kotbo.date_range_picker": [
        (LOCALE, OUR_LOCALE),
        ('"labels": labels', f'"texts": {as_map(DATE_PICKER)}, "labels": labels'),
    ],
    "kotbo.amount_range": [(LOCALE, OUR_LOCALE)],
    "kotbo.calendar": [(LOCALE, OUR_LOCALE)],
    "kotbo.delta": [
        ("nouveau", f"{{{{ {say('anx_delta_new')} }}}}"),
        (
            '{%- if rounded == 0 %}={% else %}{% if rounded > 0 %}+{% else %}−{% endif %}{{ <kotbo.number value={rounded | abs}/> }}{% if unit == "pct" %} %{% elif unit == "pts" %} pts{% endif %}{% endif %}',
            "{%- if rounded == 0 %}={% else %}{% if rounded > 0 %}+{% else %}−{% endif %}{% set size = rounded | abs %}{% set written = kotbo_number(value=size) %}"
            f'{{% if unit == "pct" %}}{PERCENT}{{% elif unit == "pts" %}}{{{{ {say("anx_unit_points", ", value=written")} }}}}{{% else %}}{{{{ written }}}}{{% endif %}}{{% endif %}}',
        ),
    ],
    "kotbo.share_bar": [
        (
            "{% if total == 0 %}0{% else %}{{ (segment.value * 100 / total) | round | int }}{% endif %} %",
            f"{{% set share = 0 %}}{{% if total != 0 %}}{{% set share = segment.value * 100 / total %}}{{% endif %}}{{% set written = kotbo_number(value=share, digits=0) %}}{PERCENT}",
        )
    ],
    "kotbo.metric_tabs": [
        ("Période précédente : {{ metric.previous }}", f"{{{{ {say('anx_previous_period', ', value=metric.previous')} }}}}"),
    ],
    "kotbo.top_list": [
        (
            "{%- if total_display %}Total : {{ total_display }}{% elif total is not none %}Total : {{ <kotbo.number value={total}/> }}{% endif %}",
            f"{{%- if total_display %}}{{{{ {say('anx_top_total', ', value=total_display')} }}}}"
            f"{{% elif total is not none %}}{{% set written = kotbo_number(value=total) %}}{{{{ {say('anx_top_total', ', value=written')} }}}}{{% endif %}}",
        ),
        (
            "· Période précédente : {% if prev_total_display %}{{ prev_total_display }}{% else %}{{ <kotbo.number value={prev_total}/> }}{% endif %}",
            "· {% set before = prev_total_display or kotbo_number(value=prev_total) %}"
            f"{{{{ {say('anx_previous_period', ', value=before')} }}}}",
        ),
    ],
    "kotbo.cohort_table": [
        (MONTHS, ""),
        ("{{ cohort.week[8:10] | int }} {{ months[(cohort.week[5:7] | int) - 1] }}", "{{ kotbo_day(day=cohort.week) }}"),
        ("{{ <kotbo.number value={value} digits={0}/> }} %", f"{{% set written = kotbo_number(value=value, digits=0) %}}{PERCENT}"),
        (
            "{{ <kotbo.number value={weighted / people} digits={0}/> }} %",
            f"{{% set mean = weighted / people %}}{{% set written = kotbo_number(value=mean, digits=0) %}}{PERCENT}",
        ),
    ],
    "kotbo.trend_chart": [
        (MONTHS, ""),
        ('(d[8:10] | int) ~ " " ~ months[(d[5:7] | int) - 1]', "kotbo_day(day=d)"),
    ],
    "kotbo.analytics_chart_card": [
        ('"label": "Courbe"', f'"label": {say(KEYS["Courbe"])}'),
        ('"label": "Barres"', f'"label": {say(KEYS["Barres"])}'),
        ('"label": "Tableau"', f'"label": {say(KEYS["Tableau"])}'),
        ('"height": height}', f'"height": height, "texts": {as_map(CHART_CARD)} }}'),
    ],
}

# `kotbo.number` whole: it writes numbers as French does.
NUMBER = "\n{{- kotbo_number(value=value, digits=digits) -}}\n"

# The same texts in the scripts, which read those the template gives them.
SCRIPTS = {
    "forms": [("{ ...DRP_LABELS, ...config.labels }", "{ ...config.texts, ...config.labels }")],
    "analytics": [
        ("function seriesOf({ spec, state }, metric) {", "function seriesOf({ spec, state }, metric) {\n    const { texts } = spec;"),
        ("label: 'Période précédente', values", "label: texts.previous, values"),
        ("label: 'Moyenne mobile'", "label: texts.smoothed"),
        ("label: 'Prévision'", "label: texts.forecast"),
        ("'Période')", "props.period)"),
        ("label: 'Période préc.'", "label: spec.texts.previous"),
        ("missing: 'N/A' }", "missing: 'N/A', period: spec.texts.period }"),
        ("{ caption: metric.label }", "{ caption: metric.label, period: spec.texts.period }"),
        ("function fmtDelta(delta) {", "function fmtDelta(delta, unknown) {"),
        ("return 'nouveau'", "return unknown"),
        (
            "${Math.abs(rounded).toLocaleString(locale(), { maximumFractionDigits: 1 })} %`",
            "${(Math.abs(rounded) / 100).toLocaleString(locale(), { style: 'percent', maximumFractionDigits: 1 })}`",
        ),
        ("if (spec.facts) return;", "if (spec.facts) return;\n    const { texts } = spec;"),
        ("label: sum ? 'Total' : 'Moyenne'", "label: sum ? texts.total : texts.average"),
        ("label: 'Moyenne', value: format(average)", "label: texts.average, value: format(average)"),
        ("label: 'Pic'", "label: texts.peak"),
        ("label: 'Minimum'", "label: texts.lowest"),
        (
            "label: 'Tendance', value: fmtDelta(trend), sub: 'vs début', tone, title: 'vs début'",
            "label: texts.trend, value: fmtDelta(trend, texts.new), sub: texts.since_start, tone, title: texts.since_start",
        ),
        ("'Prévision indisponible sur cette période'", "spec.texts.no_forecast"),
    ],
}

TAG = re.compile(r"(\{\{.*?\}\}|\{%.*?%\}|\{#.*?#\})", re.S)
SPOKEN = re.compile(r"""(?:^|\s)(?:aria-label|title|placeholder|alt|data-kotbo-tip)="([^"]*)\"""")
PHRASE = re.compile(
    r"""(^|[>"])(\s*)(""" + "|".join(re.escape(text) for text in sorted(KEYS, key=len, reverse=True)) + r""")(\s*)(?=[<"]|$)"""
)


def with_our_texts(html: str, seen: set[str], problems: list[str]) -> str:
    def component(match: re.Match) -> str:
        name, taken, body = match[1], match[2], match[3]
        if name in NOT_CALLED:
            return match[0]
        ours = []

        def parameter(found: re.Match) -> str:
            text = found[2]
            if text == "fr-FR":
                return f'{found[1]}: string = ""'
            if text in KEYS:
                ours.append(f"{{%- set {found[1]} = {found[1]} or {say(KEYS[text])} -%}}")
                return f'{found[1]}: string = ""'
            if re.search(r"[A-ZÀ-Ý ]", text) and not text.startswith("#") and text not in SAME_EVERYWHERE | {"kotbo-btn kotbo-btn-tonal"}:
                problems.append(f"{name}: a text without a key in texts.py: {text}")
            return found[0]

        taken = re.sub(r'(\w+): string = "([^"]*)"', parameter, taken)
        if name == "kotbo.number":
            body = NUMBER
        elif name in SENTENCES:
            seen.add(name)
            body = replaced(body, SENTENCES[name], name, problems)
        parts = TAG.split(body)
        for at in range(0, len(parts), 2):
            parts[at] = PHRASE.sub(lambda text: f"{text[1]}{text[2]}{{{{ {say(KEYS[text[3]])} }}}}{text[4]}", parts[at])
        body = "".join(parts)
        for text in left(body):
            problems.append(f"{name}: a text without a key in texts.py: {text}")
        body = "\n" + "\n".join(ours) + body if ours else body
        return f"{{% component {name}({taken}) -%}}{body}{{%- endcomponent {name} %}}"

    return COMPONENT.sub(component, html)


def left(body: str) -> list[str]:
    """The words still written in the template itself, shown or read out."""
    bare = TAG.sub("\0", body)
    texts = SPOKEN.findall(bare) + re.sub(r"<[^>]*>", "\0", bare).split("\0")
    words = (part.strip() for text in texts for part in text.split("\0"))
    return [word for word in words if re.search(r"[A-Za-zÀ-ÿ]", word) and word not in SAME_EVERYWHERE]


def missing_keys(locales) -> list[str]:
    """The keys above that a language of `locales/` doesn't have."""
    used = {*KEYS.values(), *DATE_PICKER.values(), *CHART_CARD.values()}
    used |= {"anx_delta_new", "anx_previous_period", "anx_top_total", "anx_unit_points", "percent"}
    return [
        f"{language}/dashboard.json: no {key}"
        for language in ("fr", "en")
        for key in sorted(used - json.loads((locales / language / "dashboard.json").read_text()).keys())
    ]
