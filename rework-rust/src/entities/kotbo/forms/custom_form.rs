use runique::prelude::*;

model! {
    CustomForm,
    table: "custom_forms",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        description: text [nullable],
        is_active: bool [default: true],
        is_recruitment: bool [default: false],
        // Force la connexion Discord avant de pouvoir remplir le formulaire.
        // Toujours vrai pour les formulaires de recrutement (voir isRecruitment).
        requires_discord_auth: bool [default: false],
        // Nombre de réponses autorisées par membre Discord ; null = illimité.
        // Fixé, il impose la connexion Discord : sans elle, on ne sait pas qui répond.
        max_submissions_per_user: int [nullable],

        // ── Fermeture automatique (tous les formulaires) ─────────────────────────
        // Regles dans formClosure.ts. null = pas de limite.
        // Plus aucune reponse acceptee a partir de cette date.
        closes_at: timestamp [nullable],
        // Nombre total de reponses acceptees, tous membres confondus.
        max_submissions: int [nullable],

        // Structure du formulaire (même format que RecruitmentForm)
        structure: json_binary [required],

        // Apparence personnalisée : bannière, logo, couleurs, police, radius...
        // Voir CustomFormTheme dans customFormService.ts
        theme: json_binary [nullable],
        // CSS custom, sanitizé côté serveur à la sauvegarde ET au service
        custom_css: text [nullable],

        // Hiérarchie staff associée (formulaires de recrutement) : détermine le
        // rôle/grade attribué automatiquement lors de l'embauche depuis ce formulaire.
        // null = comportement historique (rôle le plus bas toutes hiérarchies confondues).
        hierarchy_id: Pk [nullable],
        // Parcours de recrutement (voir RecruitmentFlow dans @kotbo/shared). null = un entretien oral.
        recruitment_flow: json_binary [nullable],

        // ── Fermeture automatique (formulaires de recrutement) ───────────────────
        // Ferme le poste a X candidatures en attente ; il rouvre quand l'une d'elles
        // est tranchee (retenue pour l'oral ou refusee).
        max_pending_candidatures: int [nullable],
        // Ferme le poste a X candidats recrutes (oral reussi).
        max_accepted_candidatures: int [nullable],
        // RESET : le compteur d'acceptes repart a 0 a chaque reouverture manuelle.
        // TOTAL : tous les acceptes du formulaire comptent, depuis toujours.
        accepted_cap_mode: text [default: "RESET"],
        accepted_count: int [default: 0],
        // PENDING | ACCEPTED (recrutement), DATE | FULL (closesAt, maxSubmissions)
        // quand Kotbo a ferme le formulaire lui-meme. Seule une
        // fermeture automatique se rouvre automatiquement : une fermeture a la main
        // n'est jamais annulee par le bot.
        auto_closed_reason: text [nullable],

        // Relation optionnelle vers un Event (événement d'inscription)

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "custom_forms_guildId_fkey",
        belongs_to: StaffHierarchy via hierarchy_id [set_null, cascade] as "custom_forms_hierarchyId_fkey",
        has_many: BanAppealConfig via form_id as appeal_configs,
        has_many: Event via form_id as events,
        has_many: CustomFormSubmission via form_id as submissions,
        has_many: RecruitmentCandidature via custom_form_id as candidatures,
    },
    meta: {
        indexes: [
            (guild_id) as "custom_forms_guildId_idx",
            (hierarchy_id) as "custom_forms_hierarchyId_idx",
        ],
    },
}
