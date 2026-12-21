use runique::prelude::*;

// ⚠️ Les sept lignes valent `true` par défaut, et ce n'est pas un détail de
// confort : avant cette table, un membre du staff pouvait TOUT faire sur
// n'importe quel salon temporaire. Un défaut restrictif fermerait au premier
// enregistrement des portes que personne n'a demandé à fermer, et ferait
// diverger le dashboard (qui lit les défauts du schéma) du bot (pour qui une
// absence de ligne vaut le comportement d'avant). Poser des limites est un
// geste explicite de l'administrateur.
model! {
    TempVoiceModPermissionsConfig,
    table: "temp_voice_mod_permissions_configs",
    columns: camelCase,
    // Une seule configuration par serveur.
    pk: guild_id => Pk,
    {
        // Un modérateur (isStaff) peut renommer n'importe quel salon temporaire.
        can_rename: bool [default: true],
        // Un modérateur peut changer la limite de places.
        can_change_limit: bool [default: true],
        // Un modérateur peut verrouiller / déverrouiller un salon.
        can_lock: bool [default: true],
        // Un modérateur peut changer qui a le droit d'écrire dans le salon.
        can_change_write_mode: bool [default: true],
        // Un modérateur peut expulser ou bannir un membre du salon.
        can_kick_or_ban: bool [default: true],
        // Un modérateur peut réserver le salon à un rôle.
        can_reserve: bool [default: true],
        // Un modérateur peut transférer la propriété du salon.
        can_transfer: bool [default: true],

        // Comment se comportent les sous-panneaux éphémères du salon.
        //
        // `false` — chaque action ouvre un éphémère de plus. C'est le comportement
        // livré, et il reste le défaut : personne n'a demandé qu'on le change.
        // `true` — un seul éphémère, réécrit sur place, avec un bouton « Retour ».
        // Trois messages pour une réservation (le menu, le choix, le verdict)
        // deviennent un seul.
        panel_compact_mode: bool [default: false],

        // Les rôles proposés dans le menu « Réserver le salon ».
        //
        // Vide — le menu laisse choisir n'importe quel rôle du serveur, ce qui est
        // le comportement livré. Non vide — seuls ces rôles sont proposés, et un
        // propriétaire ne peut plus réserver son salon à un rôle que
        // l'administration n'a pas prévu.
        reservable_role_ids: array(text) [nullable, default: []],

        // Ce qu'on fait des personnes déjà dans le salon qui n'ont pas le rôle au
        // moment où il est réservé.
        //
        // Réserver ne déplace personne : les gens restent dans un salon qu'ils
        // n'auraient plus le droit de rejoindre. `ASK` pose la question au
        // propriétaire, et ne la pose que lorsqu'il y a quelqu'un à qui elle
        // s'applique. Les trois autres valeurs tranchent d'avance.
        // ASK | NOTHING | MOVE | DISCONNECT
        reservation_overflow: text [default: "ASK"],

        // Salon vers lequel déplacer, quand la décision est « MOVE ». Absent, le
        // déplacement se rabat sur une déconnexion — annoncée comme telle.
        reservation_fallback_channel_id: text [nullable],

        // Organisation du panneau de gestion du salon temporaire.
        //
        // `CLASSIC` (défaut) — les trois portes actuelles (Salon / Membres /
        // Propriété), chacune un éphémère séparé, avec recherche de n'importe qui
        // du serveur. C'est le comportement livré aujourd'hui, donc le défaut :
        // un déploiement ne doit rien changer tant qu'un administrateur n'a pas
        // ouvert l'onglet.
        // `FLAT` — tout sur un seul écran, actions limitées aux seuls membres
        // déjà présents en vocal, pas de recherche.
        // CLASSIC | FLAT
        panel_mode: text [default: "CLASSIC"],

        // Mise en page des six valeurs d'état du salon (État / Places / Écriture /
        // Autorisés / Bannis / Réservé).
        //
        // `GRID3` (défaut) reproduit les six champs inline actuels : rien ne
        // change tant que l'administrateur n'a pas choisi une autre disposition.
        // GRID3 | GRID2 | TABLE | CARDS
        state_layout: text [default: "GRID3"],

        // Palette utilisée uniquement pour les rendus image du panneau (aucun
        // effet sur les embeds ou les Components V2, qui suivent le thème Discord
        // du client). `NEUTRAL` (défaut) reproduit le rendu actuel.
        // NEUTRAL | DARK | LIGHT
        state_colors: text [default: "NEUTRAL"],

        // Format d'affichage du panneau de gestion.
        //
        // `V1` — embed classique à champs inline.
        // `V2` (défaut) — Container Components V2. Le défaut vaut V2 et non V1
        // parce que c'est déjà le comportement livré aujourd'hui : le patch qui
        // convertit tout en V2 s'applique sans bascule, avant même cette colonne.
        // V1 | V2
        panel_components: text [default: "V2"],

        // Ce que fait le bouton « Réserver » quand la personne n'a AUCUN des
        // rôles listés dans `reservableRoleIds`.
        //
        // `MEMBERS` — un UserSelect multiple verrouille le salon et autorise les
        // personnes choisies individuellement.
        // `ANY_ROLE` (défaut) — le menu propose n'importe quel rôle du serveur :
        // c'est le comportement livré aujourd'hui, donc le défaut qui ne change
        // rien tant que l'administrateur n'a pas ouvert l'onglet.
        // `FORBIDDEN` — refus motivé, aucune réservation possible dans ce cas.
        // MEMBERS | ANY_ROLE | FORBIDDEN
        reservation_fallback_mode: text [default: "ANY_ROLE"],

        // ⚠️ L'INTERRUPTEUR de la personnalisation par générateur — et c'est d'abord
        // une SORTIE DE SECOURS, pas un confort.
        //
        // `false` (défaut) — les cinq réglages ci-dessus valent pour TOUS les salons
        // du serveur, générateur principal comme additionnels. Les surcharges posées
        // sur les générateurs ne sont même pas lues.
        // `true` — chaque salon suit d'abord la surcharge de SON générateur
        // (`Guild.tempVoiceGenerators`), et retombe champ par champ sur le réglage du
        // serveur pour tout ce que ce générateur ne surcharge pas.
        //
        // Le défaut est FAUX délibérément : au déploiement, aucun serveur existant ne
        // change de comportement, et on allume quand on veut. Si la personnalisation
        // par générateur pose le moindre problème en production, la couper depuis le
        // dashboard suffit à revenir au comportement actuel — sans redéploiement.
        //
        // Couper l'interrupteur IGNORE les surcharges, il ne les EFFACE PAS : elles
        // restent dans `Guild.tempVoiceGenerators` et reviennent telles quelles au
        // rallumage. Les effacer serait une perte de données silencieuse, et rien ne
        // distinguerait plus « éteint » de « jamais réglé ».
        per_generator_presentation: bool [default: false],

        // Passation d'un salon dont le propriétaire part.
        //
        // Le propriétaire qui part en laissant du monde reçoit en MP le menu des
        // présents, valable `handoverDelaySeconds` secondes (10 à 300) : pendant ce
        // temps, seuls son choix et le staff changent la propriété.
        handover_dm_enabled: bool [default: true],
        handover_delay_seconds: int [default: 30],
        // Sans choix (délai écoulé, MP fermés ou désactivés), un message
        // « Récupérer le salon » est posté dans le chat du salon.
        claim_embed_enabled: bool [default: true],
        // Qui peut récupérer le salon : tout membre présent (modérateurs compris)
        // ou le staff seul. Le staff le peut à tout moment.
        // present | moderators
        claim_who: text [default: "present"],
        // Le staff peut annuler la réclamation d'un membre : le salon redevient à
        // récupérer.
        moderator_claim_override: bool [default: true],
        // Un salon vide est supprimé. Faux : il reste, et le premier qui entre
        // peut le récupérer.
        delete_when_empty: bool [default: true],

        // Où se trouve la mention qui notifie le propriétaire à la création du salon.
        //
        // `panel` (défaut) — dans le panneau de gestion lui-même, comme avant cette
        // colonne : rien ne change tant que l'administrateur n'a pas choisi.
        // `message` — dans un message distinct au-dessus du panneau (la notification
        // part même si le panneau est en Components V2).
        // `none` — aucune mention : le propriétaire n'est pas notifié.
        // panel | message | none
        owner_mention_placement: text [default: "panel"],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "temp_voice_mod_permissions_configs_guildId_fkey",
    },
}
