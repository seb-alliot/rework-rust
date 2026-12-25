use runique::prelude::*;

model! {
    TagAutomodRule,
    table: "tag_automod_rules",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        enabled: bool [default: true],
        // BLOCK | ALLOW
        effect: text [default: "BLOCK"],
        // SERVER | TEXT
        target_type: text [required],
        target_guild_id: text [nullable],
        // Nom et icône du serveur au moment de la règle (affichage seulement).
        target_name: text [nullable],
        target_icon: text [nullable],
        pattern: text [nullable],
        // EXACT | CONTAINS | REGEX
        match_mode: text [default: "EXACT"],

        action: text [default: "ALERT"],
        duration_min: int [nullable],
        role_id: text [nullable],
        // Texte du ticket ou du MP (variables : {user}, {tag}, {server}, {delay}).
        message: text [nullable],

        // Escalade : si le tag est encore affiché après ce délai, `escalateAction`.
        escalate_after_min: int [nullable],
        escalate_action: text [nullable],
        escalate_duration_min: int [nullable],

        // Blocage temporaire (posé après une vague) : la règle s'éteint à cette date.
        expires_at: timestamp [nullable],
        // MANUAL | TEMPLATE | WAVE
        source: text [default: "MANUAL"],
        created_by: text [nullable],
        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    meta: {
        indexes: [
            (guild_id) as "tag_automod_rules_guildId_idx",
            (target_guild_id) as "tag_automod_rules_targetGuildId_idx",
        ],
    },
}
