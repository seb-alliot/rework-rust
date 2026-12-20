use runique::prelude::*;

model! {
    CodePoliceRule,
    table: "code_police_rules",
    pk: id => Pk,
    enums: {
        CodePoliceRuleCategory: [
            Signal = "SIGNAL",
            Danger = "DANGER",
            LanguageFeedback = "LANGUAGE_FEEDBACK",
        ],
        CodePoliceMatchType: [
            Exact = "EXACT",
            Regex = "REGEX",
        ],
        CodePoliceSeverity: [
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

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, category),
            (category, enabled),
            (language),
        ],
    },
}
