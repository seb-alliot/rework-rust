use runique::prelude::*;

model! {
    TagAutomodConfig,
    table: "tag_automod_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        enabled: bool [default: false],
        // Mode test : chaque décision est notée au journal, rien n'est appliqué.
        test_mode: bool [default: false],
        on_join: bool [default: true],
        on_tag_change: bool [default: true],
        exempt_role_ids: array(text) [nullable, default: []],
        exempt_user_ids: array(text) [nullable, default: []],
        // Salon des alertes staff (repli : salon de logs du serveur).
        alert_channel_id: text [nullable],

        // Liste blanche : seuls les tags couverts par une règle « autoriser » passent.
        allowlist_only: bool [default: false],
        allowlist_action: text [default: "ALERT"],
        allowlist_duration_min: int [nullable],

        // Serveurs signalés par plusieurs serveurs Kotbo.
        shared_list_enabled: bool [default: false],
        shared_list_action: text [default: "ALERT"],
        shared_list_duration_min: int [nullable],
        // Listes de tags prédéfinies par Kotbo (@kotbo/shared) : catégories activées, vide = éteint.
        preset_categories: array(text) [nullable, default: []],
        preset_action: text [default: "ALERT"],
        preset_duration_min: int [nullable],
        // Tags retirés des listes par le serveur (faux positifs).
        preset_excluded: array(text) [nullable, default: []],

        // Vague d'arrivées portant le même tag. ADAPTIVE | FIXED ; SOFT | NORMAL | STRICT.
        wave_enabled: bool [default: false],
        wave_mode: text [default: "ADAPTIVE"],
        wave_preset: text [default: "NORMAL"],
        wave_threshold: int [default: 5],
        wave_window_sec: int [default: 120],
        wave_action: text [default: "JAIL"],
        wave_duration_min: int [nullable],
        // Durée du blocage temporaire du tag après une vague (0 = pas de blocage).
        wave_block_hours: int [default: 24],
        wave_report_fleet: bool [default: true],

        // Compte récent qui porte un tag. ANY | UNKNOWN (tag non autorisé explicitement).
        new_account_enabled: bool [default: false],
        new_account_days: int [default: 7],
        new_account_scope: text [default: "UNKNOWN"],
        new_account_action: text [default: "ALERT"],
        new_account_duration_min: int [nullable],

        // Membres déjà présents qui prennent le même tag en peu de temps.
        mass_adopt_enabled: bool [default: false],
        mass_adopt_threshold: int [default: 5],
        mass_adopt_window_min: int [default: 60],
        mass_adopt_action: text [default: "ALERT"],

        // Tag qui imite celui du serveur (homoglyphes, lettres doublées).
        impersonation_enabled: bool [default: false],
        impersonation_action: text [default: "ALERT"],
        impersonation_duration_min: int [nullable],

        updated_at: timestamp [auto_now_update],
    },
}
