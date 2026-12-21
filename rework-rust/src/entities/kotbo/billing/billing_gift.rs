use runique::prelude::*;

// Kotbo offert à un serveur.
//
// Un cadeau n'est pas un abonnement : c'est un paiement unique (ou un geste
// commercial) qui ouvre une offre pour une durée fixe, sans reconduction et
// sans carte enregistrée chez le bénéficiaire. Il ne touche donc jamais aux
// colonnes `stripeSubscription*` du serveur - seulement à son offre et à sa
// date d'expiration d'accès, via `planService` et `accessService`.
//
// Trois façons d'offrir cohabitent, d'où `source` :
//   - `PURCHASE_CODE`   : payé en ligne, sans destinataire connu au moment de
//                         l'achat. Produit un `code` à transmettre, que le
//                         bénéficiaire active depuis sa page Facturation.
//   - `PURCHASE_DIRECT` : payé en ligne pour un serveur désigné. Appliqué dès
//                         que Stripe confirme le paiement, sans code.
//   - `ADMIN`           : posé à la main depuis l'administration Kotbo
//                         (partenariat, dédommagement, essai prolongé). Aucun
//                         paiement associé.
model! {
    BillingGift,
    table: "billing_gifts",
    columns: camelCase,
    pk: id => Pk,
    {
        // Code à transmettre au bénéficiaire, pour les cadeaux sans destinataire.
        // Null pour un cadeau direct ou administratif : il n'y a rien à activer.
        code: text [nullable, unique],
        // Offre offerte (`PLUS`, `PRO`, `ULTIMATE`…) et durée, en mois.
        plan: text [required],
        months: int [required],
        // Qui offre. Compte Discord de l'acheteur, ou de l'administrateur Kotbo qui
        // a posé le geste commercial.
        purchased_by_id: text [required],
        // Serveur depuis lequel l'achat a été lancé. Sert au support à retrouver le
        // parcours ; ce n'est pas forcément le bénéficiaire.
        purchased_from_guild_id: text [nullable],
        // Serveur destinataire choisi à l'achat (`PURCHASE_DIRECT`, `ADMIN`).
        target_guild_id: text [nullable],
        source: text [default: "PURCHASE_CODE"],
        // Session Stripe du paiement unique. Null pour un cadeau administratif.
        // L'unicité rend le webhook idempotent : une session déjà appliquée ne peut
        // pas créditer une seconde fois.
        stripe_session_id: text [nullable, unique],
        // Montant réellement facturé, en centimes, tel qu'annoncé à l'acheteur.
        amount_cents: int [nullable],
        // Renseigné quand Stripe a confirmé l'encaissement. Un cadeau non payé
        // n'ouvre rien : c'est cette date qui autorise l'activation.
        paid_at: timestamp [nullable],
        // Serveur qui a effectivement reçu l'offre, et quand. Tant que c'est null,
        // le cadeau est en attente : code non transmis, ou paiement non confirmé.
        redeemed_by_guild_id: text [nullable],
        redeemed_by_id: text [nullable],
        redeemed_at: timestamp [nullable],
        // Fin de la période offerte, recopiée pour l'affichage et le support.
        expires_at: timestamp [nullable],
        // Note libre : nom du bénéficiaire, contexte commercial, motif du geste.
        note: text [nullable],
        created_at: timestamp [auto_now],
    },
    meta: {
        indexes: [
            (purchased_by_id, created_at) as "billing_gifts_purchasedById_createdAt_idx",
            (target_guild_id) as "billing_gifts_targetGuildId_idx",
            (redeemed_by_guild_id) as "billing_gifts_redeemedByGuildId_idx",
        ],
    },
}
