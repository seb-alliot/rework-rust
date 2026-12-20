use runique::prelude::*;

// Où en est chaque serveur de son parcours, et ce qu'il rapporte.
//
// Dérivé du journal, mis à jour à chaque événement. Deux raisons de le tenir
// à part plutôt que de tout recalculer :
//
//   - une cohorte de rétention qui rescanne le journal entier à chaque
//     affichage ne tient pas la charge, alors qu'ici c'est une seule requête ;
//   - il survit à la purge des événements. Un serveur parti il y a deux ans
//     doit rester comptable dans les courbes historiques, même quand les
//     lignes qui racontent son départ ont disparu.
//
// Ne contient aucune donnée personnelle : des dates, des montants, un plan.
model! {
    GuildLifecycle,
    table: "guild_lifecycles",
    pk: guild_id => Pk,
    {
        // ── Provenance ────────────────────────────────────────────────────────────
        // Canal d'entrée, tel que `classifyReferrer` l'a déduit (`google`,
        // `discord`…). C'est la réponse à « d'où viennent les serveurs qui paient ».
        source: text [nullable],
        campaign: text [nullable],
        // Bouton qui a produit le clic d'invitation.
        content: text [nullable],
        // SELF_SERVE | CODE | STAFF_LINK | GIFT | ADMIN. Distinct de `source` : un
        // serveur peut arriver par Google puis être activé par un code partenaire.
        activation_origin: text [nullable],
        // Instance white-label, pour isoler ou agréger selon la question posée.
        instance_id: text [nullable],

        // ── Horodatage du tunnel ──────────────────────────────────────────────────
        invited_at: timestamp_tz [nullable],
        dashboard_first_opened_at: timestamp_tz [nullable],
        onboarding_started_at: timestamp_tz [nullable],
        onboarding_completed_at: timestamp_tz [nullable],
        // Dernière étape atteinte du parcours de configuration.
        onboarding_last_step: text [nullable],
        // Toutes les étapes vues, avec leur horodatage. Sert à mesurer le temps
        // passé par écran et à repérer les allers-retours.
        onboarding_steps: json [nullable],
        // Temps total passé dans le parcours, en secondes.
        onboarding_seconds: int [nullable],

        pricing_viewed_at: timestamp_tz [nullable],
        checkout_started_at: timestamp_tz [nullable],
        checkout_abandoned_at: timestamp_tz [nullable],
        trial_started_at: timestamp_tz [nullable],
        trial_ends_at: timestamp_tz [nullable],
        trial_converted_at: timestamp_tz [nullable],
        first_paid_at: timestamp_tz [nullable],

        // ── État commercial courant ───────────────────────────────────────────────
        plan: text [default: "FREE"],
        interval: text [nullable],
        // Revenu mensuel normalisé, en centimes : un abonnement annuel est ramené au
        // mois. Recalculé à partir du dernier montant réellement facturé, jamais du
        // tarif affiché - une remise, un cadeau ou un prix négocié rendrait le
        // second faux.
        mrr_cents: int [default: 0],
        // Total encaissé depuis le début, en centimes. Base de la valeur vie client.
        lifetime_cents: int [default: 0],

        // ── Sortie ────────────────────────────────────────────────────────────────
        churned_at: timestamp_tz [nullable],
        // VOLUNTARY | PAYMENT_FAILED | TRIAL_EXPIRED | BOT_REMOVED | DOWNGRADE
        churn_reason: text [nullable],
        bot_removed_at: timestamp_tz [nullable],
        // Un serveur qui remet le bot après l'avoir retiré : compté, pas écrasé.
        // Sans ce compteur, une réinstallation ressemblerait à une acquisition
        // neuve et gonflerait le haut du tunnel.
        reinstall_count: int [default: 0],

        // ── Segmentation ──────────────────────────────────────────────────────────
        // Effectif à l'arrivée et effectif courant. Le palier tarifaire se lit sur
        // le second, la cohorte sur le premier : un serveur qui a triplé de taille
        // depuis son arrivée ne doit pas changer de cohorte rétroactivement.
        member_count_at_invite: int [nullable],
        member_count: int [nullable],
        // Type de communauté déclaré à l'étape Kind du parcours, et pistes choisies
        // à l'étape Tracks. Dit à quel public Kotbo se vend réellement.
        server_kind: text [nullable],
        tracks: json [default: "[]"],
        locale: text [nullable],
        timezone: text [nullable],

        updated_at: timestamp_tz [auto_now_update],
    },
    meta: {
        indexes: [
            (plan, churned_at),
            (source),
            (first_paid_at),
            (churned_at),
            (invited_at),
        ],
    },
}
