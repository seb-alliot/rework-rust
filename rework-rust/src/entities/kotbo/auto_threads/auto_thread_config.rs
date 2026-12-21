use runique::prelude::*;

model! {
    AutoThreadConfig,
    table: "auto_thread_configs",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        channel_id: text [required],

        // Nom affiché dans le dashboard (« Bugs », « Médias »...).
        name: text [default: "Configuration"],
        enabled: bool [default: true],
        // Ordre d'évaluation dans le salon, du plus petit au plus grand.
        position: int [default: 0],

        // ── Déclenchement ──────────────────────────────────────────────────────────
        // all | text | links | media | custom
        trigger: text [default: "all"],
        // Arbre de conditions, lu quand `trigger` vaut `custom`.
        conditions: json_binary [nullable],

        // ── Nommage du fil ─────────────────────────────────────────────────────────
        // first_line | author | author_first_line | date | custom
        naming_mode: text [default: "author_first_line"],
        // Règles essayées dans l'ordre quand `namingMode` vaut `custom` (5 max).
        naming_rules: json_binary [nullable],

        // ── Fil créé ───────────────────────────────────────────────────────────────
        // Durée d'inactivité avant archivage : 60, 1440, 4320 ou 10080 minutes.
        archive_minutes: int [default: 1440],
        // moderators | author_and_moderators | everyone
        rename_permission: text [default: "moderators"],
        // Les messages des bots et webhooks sont-ils évalués ?
        allow_bots: bool [default: false],
        // Compteur des fils ouverts, pour le placeholder {count}.
        thread_count: int [default: 0],

        // ── Messages non conformes ─────────────────────────────────────────────────
        // keep | warn | delete
        reject_action: text [default: "keep"],
        // Délai avant suppression du message (et de l'avertissement).
        reject_delay_seconds: int [default: 60],
        // Avertissement public. Vide : texte par défaut.
        reject_message: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "auto_thread_configs_guildId_fkey",
        has_many: AutoThreadCreated via config_id as threads,
    },
    meta: {
        indexes: [
            (guild_id, channel_id, position) as "auto_thread_configs_guildId_channelId_position_idx",
        ],
    },
}
