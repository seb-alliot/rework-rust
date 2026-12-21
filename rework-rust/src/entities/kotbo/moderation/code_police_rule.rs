use runique::prelude::*;

model! {
    CodePoliceRule,
    table: "code_police_rules",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        CodePoliceRuleCategory as "CodePoliceRuleCategory": [
            Signal = "SIGNAL",
            Danger = "DANGER",
            LanguageFeedback = "LANGUAGE_FEEDBACK",
        ],
        CodePoliceMatchType as "CodePoliceMatchType": [
            Exact = "EXACT",
            Regex = "REGEX",
        ],
        CodePoliceSeverity as "CodePoliceSeverity": [
            Info = "INFO",
            Warning = "WARNING",
            Danger = "DANGER",
        ],
    },
    {
        key: text [required, unique],
        guild_id: text [nullable],

        category: choice [enum(CodePoliceRuleCategory), required],
        match_type: choice [enum(CodePoliceMatchType), default: "EXACT"],
        language: text [nullable],
        pattern: text [required],
        label: text [required],
        feedback: text [required],
        severity: choice [enum(CodePoliceSeverity), default: "WARNING"],
        enabled: bool [default: true],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "code_police_rules_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, category) as "code_police_rules_guildId_category_idx",
            (category, enabled) as "code_police_rules_category_enabled_idx",
            (language) as "code_police_rules_language_idx",
        ],
    },
}
