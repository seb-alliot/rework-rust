# Résumé du portage de Kotbo en Rust

État au 23 décembre 2026, branche `rework-rust`. Tous les chemins partent de la racine du dépôt. Les numéros de ligne sont ceux de la branche, modifications non commitées comprises ; ils peuvent être décalés de quelques lignes chez toi.

## En bref

Ce fork réécrit l'API et le dashboard de Kotbo en Rust, dans le dossier `rework-rust/`. Le bot lui-même reste en TypeScript : il garde la connexion à Discord et répond encore à une partie des routes.

La règle suivie est de porter à l'identique. Quand un vrai bug est apparu pendant la relecture de ton code, il a été corrigé dans la version Rust et noté ici. Presque rien n'a été corrigé dans ton TypeScript, donc la plupart de ces bugs existent toujours chez toi.

- 614 routes d'API répondent en Rust, 447 sont encore transmises au bot.
- Les pages du dashboard sont presque toutes réécrites. Il reste surtout la mise en service d'un serveur.
- Le code compile. Il a été peu essayé : aucun test automatique n'a été lancé, et rien n'a tourné en production.

Les bugs les plus gênants sont réunis dans le tableau « À regarder en premier ».

## Ce qui a changé dans ton code

Les commits de la branche touchent 58 fichiers dans `apps/` (1 056 lignes ajoutées, 180 retirées) et aucun dans `packages/`. Aucune migration Prisma n'a été ajoutée, à part la tienne (voir plus bas).

### Bot (`apps/bot`)

| Fichier | Changement | Raison |
|---|---|---|
| `apps/bot/src/api/hono/routes/internal.ts` (nouveau), monté dans `apps/bot/src/api/hono/app.ts` | Routes `/api/internal/*`, appelées seulement par le serveur Rust | Après une écriture faite en Rust, le bot doit vider ses caches, prévenir les pages ouvertes ou envoyer un message privé. Ces routes demandent un secret dérivé de `JWT_SECRET` et répondent 404 sans lui. |
| `apps/bot/src/events/memberDirectory.ts` (nouveau), appelé dans `apps/bot/src/index.ts` | Annuaire des membres, présences, vocaux et bots écrit dans Redis, réécrit toutes les 5 minutes | Le serveur Rust n'a pas le cache de discord.js et doit pourtant afficher des noms et des avatars. |
| `apps/bot/src/launcher.ts` | Arrêt propre quand l'entrée standard se ferme, seulement si `RUNIQUE_SUBPROCESS_PORT` est défini | En développement, c'est le serveur Rust qui lance le bot. |
| `apps/bot/src/api/routes/dashboard/members.ts`, `apps/bot/src/api/shared/memberCase.ts` | Option `?banner=later` et route `GET …/members/:userId/banner` | La fiche d'un membre s'affiche sans attendre l'appel à Discord qui récupère la bannière. |
| `workflowService.ts`, `dc/learning.ts`, `notifyService.ts` | Quelques fonctions et un type exportés | Les routes internes les réutilisent. |
| `apps/bot/src/api/routes/dashboard/leadership/staff.ts` | Correction d'un bug de sondage | Voir le bug T1. |
| `apps/bot/src/api/hono/routes/public/embedWidgets.ts` | Correction d'un bug (non commitée) | Voir le bug T2. |

### Dashboard (`apps/dashboard`)

| Fichier | Changement | Raison |
|---|---|---|
| `index.html` | Contient maintenant des balises de gabarit (`{{ og_image }}`, `{% csrf %}`, `{% csp %}`, données de session) | La page est servie par Rust, qui les remplit. **Servie directement par Vite ou nginx, elle affiche ces balises telles quelles.** |
| `apps/dashboard/src/lib/api/csrf.ts` (nouveau), `apps/dashboard/src/main.ts` | Ajoute l'en-tête `X-CSRF-Token` aux écritures | Le serveur Rust l'exige. Sans jeton dans la page, les requêtes partent comme avant. |
| `apps/dashboard/src/lib/stores/auth.svelte.ts` | Lit la session écrite dans la page, sinon appelle l'API | Un aller-retour de moins au chargement. |
| `apps/dashboard/public/sw.js` | Ne met plus la page HTML en cache et efface les anciens caches | La page contient désormais le compte et le jeton. |
| `apps/dashboard/vite.config.ts` | Recharge la page après chaque build, seulement avec `vite build --watch` | Confort en développement. |
| Une trentaine de composants Svelte, `emojiParser.ts` | `style="…"` remplacé par `style:` ou par une classe | Permet une politique de sécurité (CSP) sans `unsafe-inline`. L'aspect ne doit pas changer. |
| `apps/dashboard/src/pages/PublicShop.svelte` | Le CSS de la boutique passe par `adoptedStyleSheets` | Même raison. Conséquence : les `@import` de ce CSS sont ignorés. |
| Éditeur de site (`SiteEditor.svelte`, `siteNodes.ts`, `siteCanvas.css`, `SitePageEditor.svelte`) | Alignement en classes `site-align-*`, 12 teintes de curseur au lieu de 360 | Même raison. L'ancien format d'alignement est toujours relu. |
| `MCPSettings.svelte`, `messages/fr.json`, `messages/en.json` | Guide de connexion pour « Mammouth », 10 textes par langue | C'est un ajout, à garder ou à retirer selon ton avis. |

### Racine du dépôt

`.gitignore` a deux lignes de plus et `bun.lock` une ligne modifiée (10.1.3 → 10.2.0).

Un commit du 21 décembre (`fa3ad4f83`) a supprimé par erreur neuf fichiers : `README.md`, `LICENCE`, `PLAN_ARCHITECTURE.md`, `package.json`, `package.bot.json`, `tsconfig.json`, `DockerfileDash`, `DockerfileDash.dockerignore` et `DockerfileBot.dockerignore`. Ils ont été remis le 23 décembre (`2167c1bfe`), identiques à ceux de `main`.

### Ta PR #914, fusionnée mais pas commitée

Ta séparation des pages staff et serveur (`separateStaffPages`) est fusionnée sans conflit dans la copie de travail. Les neuf fichiers concernés, dont la migration Prisma et ceux de `packages/`, sont les tiens, sans retouche.

Côté Rust, la colonne, les textes, la lecture et l'écriture du réglage sont portés. Il manque le champ dans la session, l'interrupteur dans la page et la bascule du menu.

## Bugs trouvés dans Kotbo

Ils sont classés selon leur état :

- **T** : corrigé dans ton TypeScript ;
- **R** : corrigé seulement dans l'API Rust, donc toujours présent dans ton code ;
- **P** : corrigé seulement dans les nouvelles pages, donc toujours présent dans le dashboard Svelte ;
- **N** : noté, pas corrigé.

La plupart ont été trouvés en lisant le code et n'ont pas été reproduits sur un serveur réel.

### À regarder en premier

| Bug | Pourquoi |
|---|---|
| N1 | Un dépôt Hugging Face privé peut être annoncé dans un salon |
| R1 | Une date illisible efface tous les messages enregistrés d'un serveur |
| R2 | Un non-admin peut dépasser ses droits par un workflow |
| R3 | Un formulaire de recrutement peut être déplacé vers un autre serveur |
| R4 | Du code peut être injecté dans le script Google à coller |
| R8 | Tout le staff voit des extraits de messages réservés à la modération |
| R15 | Déconnexions au renouvellement du jeton Discord |

### Corrigés dans ton TypeScript

| N° | Emplacement | Ce qui se passait | Effet |
|---|---|---|---|
| T1 | `apps/bot/src/api/routes/dashboard/leadership/staff.ts:108-110` | Le contrôle d'accès bloquait les écritures du staff non admin avant d'arriver aux routes de sondage, qui les autorisent (l. 1370 et 1418) | Un membre du staff ne pouvait ni créer un sondage ni voter |
| T2 | `apps/bot/src/api/hono/routes/public/embedWidgets.ts:50-58` | La requête demandait le champ `name` du modèle `Guild`, qui n'existe pas | `GET /api/public/widgets/:guildId/embed` répondait 500. Le nom vient maintenant de Discord. Correction ni commitée ni testée |

### Corrigés seulement dans l'API Rust

#### Droits et sécurité

| N° | Emplacement | Ce qui se passe | Effet |
|---|---|---|---|
| R1 | `apps/bot/src/api/routes/dashboard/messageLogs.ts:228-239` | Une date `before` illisible est ignorée, mais compte quand même comme filtre | Un admin qui l'envoie sans salon efface tous les messages enregistrés du serveur |
| R2 | `apps/bot/src/api/routes/dashboard/workflows.ts:80-83` | Le contrôle de hiérarchie est sauté pour tous ceux qui ont `canManageSettings`, admin ou non | Un non-admin ayant « Configurer » peut mettre dans un workflow un rôle au-dessus du sien ou une sanction qu'il ne peut pas appliquer. La route `/workflows/test`, encore servie par le bot, garde le bug |
| R3 | `apps/bot/src/api/routes/dashboard/recruitmentForms.ts:138-149`, `apps/bot/src/services/staff/recruitmentFormService.ts:213-233` | Tout le corps de la requête part en base | On peut changer `guildId` ou `apiKeyId`, donc déplacer un formulaire ou utiliser la clé d'un autre serveur |
| R4 | `apps/bot/src/api/routes/dashboard/recruitmentForms.ts:213` | Le nom du formulaire est écrit dans un commentaire du script Google généré | Un retour à la ligne dans le nom ajoute du code, que l'admin colle dans son compte Google |
| R5 | `apps/bot/src/services/staff/recruitmentFormService.ts:202-209` | Le détail d'un formulaire contient le hash de sa clé d'API | Le hash arrive dans le navigateur |
| R6 | `apps/bot/src/api/routes/dashboard/leadership/staff.ts:904-924`, `apps/bot/src/services/staff/staffManagementService.ts:1971-1993` | La modification d'un grade écrit n'importe quelle colonne reçue et ne vérifie pas le serveur du pôle | Un grade peut être rattaché au pôle d'un autre serveur |
| R7 | `apps/bot/src/services/staff/staffLeadershipService.ts:2103-2118` | L'assigné d'une tâche n'est pas vérifié | Une tâche peut être donnée au staff d'un autre serveur. Une valeur invalide répond 500 |
| R8 | `apps/bot/src/api/routes/dashboard/memberProfile.ts:61` | Le test « admin ou moderator » est vrai pour tout le staff | Des extraits de messages réservés à la modération sont visibles par tout le staff |
| R9 | `apps/bot/src/api/routes/dashboard/featureGate.ts:33` | `birthdays` manque dans `SEGMENT_FEATURE_KEYS` | L'API des anniversaires reste lisible quand la section est fermée au membre |
| R10 | `apps/bot/src/api/routes/dashboard/events.ts:133` | Le formulaire lié à un événement n'est pas vérifié à la création, ni la date | On peut lier le formulaire d'un autre serveur. Avec une date illisible, l'événement n'est jamais publié |
| R11 | `apps/bot/src/api/routes/dashboard/general.ts:904` | Le jeton de partage d'un préréglage vient de `Date.now()` et `Math.random()` | Le lien de partage est devinable |
| R12 | `apps/bot/src/api/routes/dashboard/leadership/reminders.ts:68-77` | La suppression vérifie l'auteur du rappel, mais pas le serveur | Un membre peut supprimer un de ses rappels depuis l'adresse d'un autre serveur |
| R13 | `apps/bot/src/services/integrations/outgoingWebhookSecurity.ts:104` | `localhost.` avec un point final, et quelques formes IPv6, passent le contrôle d'adresse | Une adresse interne peut être acceptée comme webhook |
| R14 | `apps/bot/src/api/routes/dashboard/updates.ts:173` et `:218` | Le serveur d'un vote ou d'un avis est pris tel quel dans la requête, et les avis ne sont pas limités | Un vote peut être attribué à n'importe quel serveur, un avis envoyé en boucle |

#### Données perdues ou fausses

| N° | Emplacement | Ce qui se passe | Effet |
|---|---|---|---|
| R15 | `apps/bot/src/api/auth/sessionStore.ts:177-203` | Plusieurs requêtes simultanées renouvellent le même jeton Discord. Discord n'accepte que la première, les autres suppriment la session | Le membre est déconnecté sans raison visible |
| R16 | `apps/bot/src/api/routes/dashboard/general.ts:929-933` | Appliquer un préréglage crée une ligne de réglages vide si le membre n'en avait pas | Son thème et ses couleurs reviennent aux valeurs par défaut |
| R17 | `apps/bot/src/services/analytics/acquisitionService.ts:388-391` | Un événement « premier accès au dashboard » est ajouté à chaque redémarrage du bot | L'historique d'acquisition contient des doublons. La date affichée par serveur, elle, reste juste |
| R18 | `apps/bot/src/services/analytics/memberInsightsService.ts:216-217` | `setMonth` est appelé avant `setDate(1)` | Le 31 de certains mois, la courbe des sanctions sur 12 mois perd le mois le plus ancien |
| R19 | `apps/bot/src/services/analytics/commandStatsService.ts:116` et `:121` | La lecture s'arrête à 200 000 lignes sans le dire | Les chiffres des très gros serveurs sont trop bas |
| R20 | `apps/bot/src/api/routes/dashboard/analytics.ts:403` | La clé de cache des cohortes ne contient pas ce qui dépend du membre | Deux membres aux droits différents peuvent recevoir la même réponse |
| R21 | `apps/bot/src/api/routes/dashboard/clans.ts:1085-1119` | Une dette est lue puis effacée ou réécrite sans verrou | Une dette contractée ou remboursée entre-temps est perdue |
| R22 | `apps/bot/src/api/routes/dashboard/leadership/absences.ts:246-251` | Les droits sont supprimés puis recréés sans transaction | Une panne entre les deux laisse le module sans droits |
| R23 | `apps/bot/src/api/routes/dashboard/modules/banned-words.ts:102` | Le code attend une erreur de doublon, mais la table n'a pas de contrainte unique | Un mot interdit peut être ajouté deux fois. En Rust, c'est encore possible si deux envois arrivent en même temps : il faudrait une migration |
| R24 | `apps/bot/src/api/routes/admin.ts:916-934` | Les mots interdits globaux sont écrits un par un, sans transaction | Une panne laisse une liste à moitié enregistrée |
| R25 | `apps/bot/src/api/hono/routes/adminSites.ts:93-94` | La suspension d'un site et la clôture de ses signalements sont deux écritures séparées | Un site peut être suspendu avec ses signalements encore ouverts |
| R26 | `apps/bot/src/api/routes/dashboard/members.ts:1172-1185` | La suspension d'un inviteur et celle de ses invitations sont séparées | L'inviteur peut être suspendu sans ses invitations |
| R27 | `apps/bot/src/services/integrations/outgoingWebhookService.ts:182` | Un caractère nul dans la réponse du destinataire empêche l'enregistrement en base | L'envoi est refait sans fin |
| R28 | `apps/bot/src/services/integrations/outgoingWebhookService.ts:205` | Le compteur d'échecs est lu puis réécrit | Des échecs simultanés se perdent, la coupure automatique tarde |
| R29 | `apps/bot/src/services/integrations/outgoingWebhookSecurity.ts:124` | Une panne DNS passagère est traitée comme une adresse interdite | L'envoi est abandonné pour de bon |
| R30 | `apps/bot/src/services/moderation/securityAuditService.ts:452` | Les détenteurs de rôles sont comptés avant le chargement des membres (l. 1283) | L'audit signale à tort des rôles « sans détenteur » |
| R31 | `apps/bot/src/services/moderation/securityAuditService.ts:837`, `:1091`, `:1299` | Une erreur de base est transformée en « pas de configuration » | L'audit annonce des protections éteintes alors qu'elles sont actives |

Les trois bugs d'envoi des webhooks sont corrigés pour l'envoi de test, qui part de Rust. Les envois automatiques et les relances partent toujours du bot et les gardent.

#### Fonctions bloquées ou comportement inattendu

| N° | Emplacement | Ce qui se passe | Effet |
|---|---|---|---|
| R32 | `apps/bot/src/services/staff/recruitmentFormService.ts:235` | La suppression d'un formulaire passe par sa clé, effacée quand son créateur quitte le staff | Le formulaire ne peut plus être supprimé (404) |
| R33 | `apps/bot/src/services/staff/recruitmentFormService.ts:128-151` | La clé et le formulaire sont créés séparément, le quota vérifié avant | Une clé peut rester orpheline, et deux créations simultanées dépassent le quota gratuit |
| R34 | `apps/bot/src/services/integrations/outgoingWebhookSecurity.ts:37` | Toutes les adresses `192.0.x.x` sont refusées | De vrais sites publics sont bloqués, alors que seules quelques plages sont réservées |
| R35 | `apps/bot/src/api/routes/dashboard/outgoingWebhooks.ts:141-142` | La limite de 10 webhooks est vérifiée avant la création, sans verrou | Deux créations simultanées la dépassent |
| R36 | `apps/bot/src/api/routes/dashboard/doingLists.ts:38-40` | Même problème pour les limites des listes et des cartes | Limites dépassables. Deux listes de même clé créées ensemble donnent une erreur 500 |
| R37 | `apps/bot/src/api/routes/dashboard/welcomeExperiments.ts:91` | `canEdit` vaut `false` pour un non-admin ayant « Configurer » | Les boutons sont cachés alors que ses écritures sont acceptées |
| R38 | `apps/bot/src/api/routes/dashboard/welcomeExperiments.ts:148-150` et `:197` | Le contrôle et le lancement d'un test A/B sont séparés, la suppression aussi | Deux tests peuvent tourner ensemble, et un test lancé au même moment peut être supprimé |
| R39 | `apps/bot/src/services/staff/simulationService.ts:98` | Les étapes d'un scénario sont à peine vérifiées | Une étape incomplète fait planter la session, qui reste « en cours » pour le modérateur |
| R40 | `apps/bot/src/services/features/tournament/tournamentService.ts:120` | Mélange par `sort(() => Math.random() - 0.5)` | Le tirage du tournoi n'est pas équitable |
| R41 | `apps/bot/src/api/hono/routes/public/publicCommunity.ts:567` et `:598` | Le quiz (1 200 requêtes/min) et le tournoi (60/min) partagent un compteur | Une salle qui joue au quiz bloque la page du tournoi pour la même adresse IP |
| R42 | `apps/bot/src/services/system/customDomain.ts:250` | Un port d'API invalide fait échouer toute la configuration Traefik | Un seul domaine mal réglé touche tous les autres |
| R43 | `apps/bot/src/api/routes/dashboard/campaigns.ts:203-262` | Le nom vide et la date illisible ne sont pas refusés à la modification, et le statut est vérifié avant la transaction | Une campagne peut perdre son nom, et ses étapes être remplacées pendant l'envoi |
| R44 | `apps/bot/src/api/routes/dashboard/clans.ts:231-245` | La date de début ou de fin envoyée seule n'est pas comparée à celle déjà enregistrée | Une saison peut finir avant d'avoir commencé |
| R45 | `apps/bot/src/api/routes/dashboard/modules/auto-thread.ts:127-146` | Un identifiant cité deux fois passe le contrôle d'ordre | Une configuration manque dans le nouvel ordre |
| R46 | `apps/bot/src/api/routes/dashboard/economy.ts:304`, `apps/bot/src/services/features/rpg/rpgRecipeService.ts:111` et `:125`, `rpgQuestService.ts:150` et `:160`, `rpgRaidService.ts:160` et `:180` | Dans un réseau de serveurs, les données sont rangées sous le serveur principal, puis comparées au serveur ouvert | Depuis un serveur secondaire, on peut créer une quête, une recette ou un boss, mais pas les modifier ni les supprimer |
| R47 | `apps/bot/src/api/routes/dashboard/channelLinks.ts:100` | Même origine : les ponts sont cherchés sous le mauvais serveur | Un pont peut être introuvable depuis un serveur du réseau |
| R48 | `apps/bot/src/services/moderation/memberTimelineService.ts:497-511` | Une nouvelle valeur vide est affichée | L'historique montre « ancien → null » |
| R49 | `apps/bot/src/api/routes/dashboard/leadership/wellbeingCare.ts:133` | Sans le membre en cache, son identifiant remplace son nom | La cellule de bien-être voit un numéro à la place d'un pseudo |
| R50 | `apps/bot/src/api/routes/admin.ts:747` et `:832` | Toute erreur est présentée comme « Utilisateur Discord introuvable » | Une panne de base est prise pour une faute de saisie |
| R51 | `apps/bot/src/api/mcp/mcpServer.ts:1039` | Un paramètre `resource=` vide remplace l'adresse par défaut | Le paramètre `iss` renvoyé au client OAuth est vide |

#### Erreurs 500 à la place d'un refus clair

Dans ces cas, une saisie invalide ou un élément absent fait échouer la base. Rust répond 400 ou 404, ou prend la valeur par défaut.

| N° | Emplacement | Déclencheur |
|---|---|---|
| R52 | `apps/bot/src/api/routes/dashboard/mcp.ts:69` | Permissions qui ne sont pas une liste |
| R53 | `apps/bot/src/api/routes/dashboard/banAppeals.ts:137` | Statut de filtre inconnu |
| R54 | `apps/bot/src/api/routes/dashboard/adminLock.ts:29` | Statut de filtre inconnu |
| R55 | `apps/bot/src/api/routes/dashboard/ghostMembers.ts:173` | `take` hors limites |
| R56 | `apps/bot/src/api/routes/dashboard/ranked.ts:148` | Corps de requête `null` |
| R57 | `apps/bot/src/api/routes/dashboard/ranked.ts:167` et `:179` | `limit=abc` |
| R58 | `apps/bot/src/api/routes/dashboard/analytics.ts:916-930` | `endDate` illisible sur la carte horaire |
| R59 | `apps/bot/src/api/routes/dashboard/analytics.ts:943` | `offset` qui n'est pas un nombre |
| R60 | `apps/bot/src/api/routes/dashboard/modules/tag-automod.ts:338` | Curseur `before` illisible |
| R61 | `apps/bot/src/api/routes/dashboard/raidProtection.ts:531` | `minScore` décimal |
| R62 | `apps/bot/src/api/routes/dashboard/members.ts:126-143` | Statut inconnu pour un compte lié |
| R63 | `apps/bot/src/api/hono/routes/adminSites.ts:70` et `:88` | Signalement ou site inconnu |
| R64 | `apps/bot/src/api/routes/admin.ts:2867` | Port d'API qui n'est pas un nombre |
| R65 | `apps/bot/src/services/features/transcriptSearch.ts:49` | Un message sans auteur fait échouer toute la liste des transcriptions |

### Corrigés seulement dans les nouvelles pages

| N° | Emplacement | Ce qui se passe dans le dashboard Svelte |
|---|---|---|
| P1 | `apps/dashboard/src/pages/Migration.svelte:127-130` et `:353-355` | Les associations sont rangées par identifiant, puis lues comme si elles l'étaient par réglage. `setting` et `value` partent donc inversés, et le bot répond « Aucune association valide » |
| P2 | `apps/dashboard/src/pages/Quests.svelte:129` et `:202-211` | Les dates d'une quête sont affichées en UTC puis relues en heure locale : elles se décalent à chaque enregistrement. Une quête désactivée est aussi réactivée |
| P3 | `apps/dashboard/src/pages/Clans.svelte:381-384` | La page lit le droit `leveling` au lieu de `clans` |
| P4 | `apps/dashboard/src/pages/EventEditor.svelte:149-153` | Retirer une option placée avant la bonne réponse change la bonne réponse du quiz |
| P5 | `apps/dashboard/src/pages/UserSettings.svelte:301-308` | Le bouton de fermeture de l'éditeur de thème ne fait rien quand le thème personnalisé est actif |
| P6 | `apps/dashboard/src/lib/api/transcripts.ts:94-98` | Une preuve de sanction est demandée au serveur sélectionné, pas à celui de la sanction |
| P7 | `apps/dashboard/src/lib/components/MemberCaseModal.svelte:1347` | Lit `guildName`, l'API envoie `serverName` : le nom du serveur manque |
| P8 | `apps/dashboard/src/lib/components/MemberCaseModal.svelte:1234` | Lit `profile.bot`, l'API envoie `isBot` : un bot n'est pas reconnu |
| P9 | `apps/dashboard/src/lib/components/MemberCaseModal.svelte:151`, `apps/dashboard/src/lib/components/home/HomeWellbeingAgenda.svelte:22` | Le bien-être est demandé même quand le module est éteint, d'où une erreur 403 |
| P10 | `apps/dashboard/src/lib/components/welcome/WelcomeExperiments.svelte:245` | Le bouton de création s'affiche sans vérifier `canEdit` |
| P11 | `apps/dashboard/src/lib/components/site/editor/AssetPicker.svelte:109` | Une image sans dimensions affiche « null×null » |
| P12 | `apps/dashboard/src/pages/ChannelHealth.svelte:397` et `:445` | Une confiance absente affiche « null% » |
| P13 | `apps/dashboard/src/lib/components/staff/OrgCanvas.svelte:381` | Le nom technique de l'icône s'affiche en texte |
| P14 | `apps/dashboard/src/pages/admin/Analytics.svelte:137` et `:143` | La comparaison avec la période précédente n'apparaît jamais : le bot attend `compare=previous` (`apps/bot/src/api/routes/admin/analytics.ts:59`) |
| P15 | `apps/dashboard/src/pages/admin/Analytics.svelte:198-199` | Le total du panneau de détail vaut toujours 0 |
| P16 | `apps/dashboard/src/pages/admin/Analytics.svelte:228` | L'export CSV des alertes répond « Vue non reconnue » |
| P17 | `apps/dashboard/src/pages/admin/Broadcast.svelte:85` et `:592` | Une date de clôture de sondage peut rester d'une annonce à l'autre |
| P18 | `apps/dashboard/src/lib/components/ServerTemplatePanel.svelte:669` | Le lien vers `/billing` perd le serveur ouvert |
| P19 | `apps/dashboard/src/pages/Home.svelte:585` | La disposition est annoncée comme enregistrée même si l'enregistrement a échoué |
| P20 | `apps/dashboard/src/lib/onboarding/steps.ts:94` | « Sa vocation » est écrit en dur, donc en français pour tout le monde |

### Notés, pas corrigés

Pour ceux-ci, la correction demande un choix de ta part, une migration, ou touche une partie encore servie par le bot. Le comportement est le même en Rust quand la route y est portée.

| N° | Emplacement | Ce qui se passe | Effet |
|---|---|---|---|
| N1 | `apps/bot/src/services/integrations/huggingFaceService.ts:130-143` | Si `HF_TOKEN` donne accès à un dépôt privé, le contrôle le considère comme public. Le suivi GitHub, lui, vérifie `private` (`githubService.ts:200`) | Le dépôt privé peut être suivi et annoncé dans un salon |
| N2 | `apps/bot/src/api/routes/dashboard/modules/tickets.ts:137` et `:670` | La réponse contient `ticketInboundEmailSecret`, et après un enregistrement toute la ligne du serveur | Le secret du relais de courriel arrive dans le navigateur |
| N3 | `apps/bot/src/api/routes/dashboard/modules/social-follows.ts:166-179` | Si Twitch ne répond pas, `streamerId` est remplacé par une valeur vide | Un suivi qui marchait peut perdre son identifiant |
| N4 | `apps/bot/src/api/routes/dashboard/leadership/staff.ts:560`, `apps/bot/src/services/staff/staffLeadershipService.ts:1104-1130` | L'identifiant Discord est écrit là où la table attend celui de la fiche staff | D'après le code, créer une note de manager échoue toujours. Le dashboard n'appelle pas cette route |
| N5 | `apps/bot/src/services/staff/staffLeadershipService.ts:1339-1352` | Le score compte les rapports de tutorat écrits par le membre, pas ceux écrits sur lui | Un tuteur qui rédige un rapport négatif perd 15 points |
| N6 | `apps/bot/src/services/staff/staffLeadershipService.ts:1240` | Le poids d'un vote vaut toujours 1 | Les sondages du staff ne sont jamais pondérés |
| N7 | `apps/bot/src/services/staff/recruitmentService.ts:520` | `setMonth(+1)` déborde en fin de mois | Un refus le 31 janvier donne une nouvelle candidature possible début mars |
| N8 | `apps/bot/src/api/routes/dashboard/recruitment.ts:132-133`, `apps/bot/src/api/shared/core.ts:614` | Le « refus automatique » n'est gardé qu'en mémoire | Le réglage se perd à chaque redémarrage. Il faut une colonne |
| N9 | `apps/bot/src/api/routes/admin.ts:334` et `:363` | La route `stats` capte aussi `stats/modules` | `stats/modules` n'est jamais atteinte |
| N10 | `apps/bot/src/api/routes/admin.ts:3041` | Le serveur à rattacher à une marque n'est pas vérifié | Serveur inconnu : erreur 500 |
| N11 | `apps/bot/src/api/routes/admin.ts:2954-2957` | `dashboardOrigin` n'est pas effacée quand on retire l'adresse du dashboard | L'ancienne adresse reste reconnue |
| N12 | `apps/bot/src/api/routes/dashboard/ranked.ts:344-350` | Un palier retiré de l'échelle est refusé (404) | Le rôle associé à ce palier ne peut plus être retiré |
| N13 | `apps/bot/src/api/routes/dashboard/events.ts:255-291`, `apps/bot/src/api/mcp/tools/write-community-new.ts:87` | Le formulaire lié n'est pas vérifié à la modification, ni par l'outil MCP | On peut lier le formulaire d'un autre serveur |
| N14 | `apps/bot/src/services/analytics/pulseService.ts:268` et `:278` | Les tickets sont cherchés sous l'identifiant du serveur, même dans un réseau | Le compte de tickets d'un serveur secondaire est faux |
| N15 | `apps/bot/src/api/routes/dashboard/clans.ts:547-557` | Un clan peut être supprimé avec des paris ouverts | Les points engagés sont perdus pour les membres |

Trois autres points sont connus sans ligne précise : l'export CSV de l'admin laisse passer des cellules qui commencent par `=`, une clé MCP créée par un non-admin est toujours refusée à l'usage, et la chronologie d'un membre peut sauter un événement si deux tombent à la même milliseconde en limite de page.

### Bugs sans emplacement vérifié

Les notes prises pendant le portage mentionnent d'autres corrections faites en Rust, dont la ligne d'origine n'a pas été retrouvée. À prendre comme des pistes :

- les questions des statistiques de quiz sont lues sans ordre ;
- un tuteur qui a aussi le rôle de modérateur perd la gestion du tutorat ;
- après un changement de langue puis de salon, l'ancien salon reste abonné aux annonces de mise à jour ;
- dans un réseau, les cohortes d'analytics et le classement de saison peuvent être vides sur un serveur secondaire.

## Ce qui existe en Rust

Le serveur utilise Runique, un framework web Rust qui fournit les routes, les modèles de base, les formulaires, les sessions et les protections de sécurité. Il s'appuie sur axum (serveur HTTP), sea-orm (l'équivalent de Prisma) et Tera (des gabarits HTML remplis côté serveur).

### Organisation de `rework-rust/`

| Dossier | Contenu |
|---|---|
| `src/guild/` | API d'un serveur Discord, rangée par thème |
| `src/pages/` | Préparation des pages du dashboard |
| `src/administration/`, `src/user/`, `src/auth/` | Console d'administration, compte, connexion |
| `src/entities/` | Les 422 modèles, un pour chaque modèle Prisma |
| `src/bot/`, `src/routes/` | Transmission des requêtes au bot, déclaration des adresses |
| `src/discord/`, `src/cache/` | Appels à Discord, Redis |
| `src/startup/`, `src/main.rs` | Démarrage et réglages du serveur |
| `templates/`, `static/`, `locales/` | HTML, JavaScript et CSS, traductions |
| `migration/` | Migrations de Runique |
| `docs/bot-routes.md` | Liste de toutes les routes, avec ce qui est porté ou non |

L'ensemble fait environ 333 000 lignes de Rust et 730 gabarits HTML.

### Partage du travail avec le bot

Toutes les requêtes arrivent au serveur Rust. S'il connaît la route, il répond. Sinon il la transmet au bot, qui répond comme avant. Les 447 routes restantes se répartissent ainsi :

| Raison | Routes |
|---|---:|
| Agissent sur Discord | 243 |
| Lisent des données de Discord | 153 |
| Verrou de l'éditeur de site | 19 |
| Lisent la mémoire du bot | 13 |
| Produisent des images | 10 |
| Autres | 9 |

Les commandes, les événements Discord et les tâches planifiées restent entièrement dans le bot. En production, le bot tourne à part ; en développement, le serveur Rust le lance.

### Base de données et Redis

Le but est que Prisma et sea-orm travaillent sur la même base PostgreSQL. Les modèles Rust reprennent tes noms de tables et de colonnes, et un script (`rework-rust/scripts/compare_databases.py`) compare les deux schémas ; sur la base de test, il ne restait plus d'écart bloquant. Runique ajoute ses propres tables, préfixées `eihwaz_`.

En local, le bot et Rust ont tourné sur la même base. En revanche, quand le serveur Rust lance lui-même le bot, il exige encore une base distincte (`BOT_DATABASE_URL`, contrôle dans `rework-rust/src/startup/bot.rs`). Ce contrôle date du début du portage et reste à revoir.

Redis est gardé, avec tes clés. Rust y lit l'annuaire des membres et demande au bot de vider ses caches après une écriture.

### Dashboard et traductions

Les pages sont écrites en HTML côté serveur, avec du JavaScript simple pour l'interaction. L'apparence doit rester la même. Le dashboard Svelte est conservé et sert encore les pages non portées.

Le français et l'anglais ont les mêmes clés dans tous les catalogues, dont environ 21 000 pour le dashboard. Les textes du bot sont lus directement dans `apps/bot/messages/`.

### Sécurité

- Les routes portées vérifient que la donnée demandée appartient au serveur ouvert.
- Les écritures demandent un jeton CSRF et une origine autorisée.
- Un membre est limité à 300 lectures et 60 écritures par minute.
- La CSP utilise un nonce, sans `unsafe-inline`. **Elle est encore en mode rapport** : elle signale les écarts dans la console du navigateur et ne bloque rien.

## Mesures

Mesures du 22 décembre 2026, client et serveurs sur la même machine (24 cœurs), sans TLS ni réseau, 10 secondes par essai, sur des routes publiques seulement. Elles ne donnent qu'un ordre de grandeur.

| Connexions | Réponse simple, Rust | Réponse simple, bot | Avec base, Rust | Avec base, bot |
|---:|---:|---:|---:|---:|
| 1 | 13 975 req/s | 14 804 req/s | 2 828 req/s | 2 560 req/s |
| 8 | 38 777 req/s | 43 770 req/s | 10 209 req/s | 4 827 req/s |
| 32 | 63 709 req/s | 44 084 req/s | 16 262 req/s | 5 334 req/s |
| 128 | 60 044 req/s | 38 494 req/s | 13 127 req/s | 3 837 req/s |

À peu de connexions, le bot est aussi rapide ou un peu plus sur une réponse simple. L'écart apparaît avec la charge et les accès à la base : à 128 connexions, 99 % des réponses avec base arrivent en moins de 16 ms en Rust et de 57 ms avec le bot. Rust utilise pour cela 5 à 12 cœurs, le bot 1,2 à 1,9.

Au repos, Rust occupe 102 Mo et les deux processus du bot environ 665 Mo. Le bot reste nécessaire, donc les deux s'additionnent aujourd'hui.

Les premiers essais sans cookie faisaient monter la mémoire de Rust sans qu'elle redescende. La cause a été trouvée et corrigée dans Runique, en trois points :

- **Une session par visiteur anonyme.** Le middleware CSRF ouvrait une session de 5 minutes à chaque requête sans cookie, même sur `robots.txt`. Il n'en ouvre plus que lorsqu'un jeton est réellement remis au visiteur, donc sur une page qui contient un formulaire.
- **Un plafond.** Les sessions sont gardées en mémoire, avec un budget réglé à 256 Mo pour Kotbo. Une session anonyme pèse environ 550 octets. Une fois le budget atteint, vers 488 000 sessions anonymes ouvertes en même temps, les nouvelles reçoivent une réponse 503 et le serveur continue de tourner.
- **La mémoire rendue au système.** Après expiration des sessions, l'allocateur gardait la mémoire libérée. La purge la rend maintenant au système.

Mesure après ces corrections, sur la page de connexion sans cookie jusqu'à saturation du magasin :

| Moment | Mémoire de Rust |
| --- | ---: |
| Avant la rafale | 167 Mo |
| Magasin plein (487 000 sessions, puis des 503) | 494 Mo |
| 4 minutes après, sessions expirées | 271 Mo |
| 7 minutes après | 275 Mo |

Il reste une centaine de Mo au-dessus du niveau de départ, que l'allocateur ne rend pas. Le retour de mémoire est mesuré sous Linux (glibc) seulement. La version Windows est écrite mais n'a pas été exécutée, et un conteneur Alpine (musl) n'en bénéficie pas.

Les routes avec connexion n'ont pas été mesurées, ni la vitesse d'affichage des pages face à Svelte.

## Pas fait, pas vérifié

### Vérification

Le code passe `cargo check` et `cargo clippy` sans erreur au 23 décembre au soir, avec 376 avertissements, presque tous sur du code pas encore utilisé. Les tests automatiques n'ont pas été lancés. Une partie des pages a été ouverte à la main ; beaucoup de routes d'écriture n'ont jamais été essayées.

L'accueil d'un serveur (`/dashboard/<id>`) faisait planter la version compilée pour la production, par débordement de pile. Un correctif est écrit et compile, mais la page n'a pas été rouverte depuis.

### Avant de l'essayer chez toi

`rework-rust/Cargo.toml` pointe vers une copie locale de Runique (`../../runique/runique`). Tel quel, le projet ne compile donc pas sur une autre machine : il faut remettre la dépendance git, en commentaire juste au-dessus, à condition que sa version publiée soit à jour.

### Reste à porter

- La mise en service d'un serveur : tickets, modération, journaux, staff, accueil, règlement, niveaux, économie, boutique, quêtes, drops et IA. L'ancien parcours Svelte sert en attendant.
- Les 447 routes encore au bot, et les sites publics `/s/…`.
- La mesure d'usage : les nouvelles pages n'envoient rien, donc `/admin/analytics/usage` se vide à mesure que les pages Svelte sont remplacées.
- L'habillage de saison, les raccourcis clavier, la bannière d'instance bloquée et la palette Ctrl K sur `/me`.
- Les anciennes adresses sans identifiant de serveur, que le bot envoie encore dans certains messages.
- Les domaines personnalisés, que Runique n'accepte pas encore.
- La déclaration du proxy. Derrière nginx ou Cloudflare, tous les visiteurs auraient la même adresse IP et partageraient les mêmes limites.

### Formulaires

Un peu plus de 160 formulaires sont écrits à partir des modèles, pour que la validation se fasse au même endroit que la base. Ils compilent, mais aucune vraie page ne les utilise : seule une page de démonstration le fait. La comparaison avec les routes a relevé 143 différences, dont 59 corrigées et 84 à traiter.

## Questions pour toi

1. Suivi Hugging Face (N1) : faut-il refuser les dépôts privés, comme pour GitHub ?
2. Suggestions : un commentaire dit qu'un modérateur de contenu voit les votants (`apps/bot/src/api/routes/dashboard/suggestions.ts:184` et `:262`), mais `suggestions` ne figure pas parmi les sections modérables. Quel comportement veux-tu ?
3. Anniversaires en réseau : `BirthdayConfig` manque dans `LOCAL_MODELS` (`apps/bot/src/services/network/networkScope.ts:22`), donc un serveur secondaire écrase les réglages du principal. Est-ce voulu ?
4. Campagnes : peut-on remettre en brouillon une campagne déjà partie, ou retirer la date d'une campagne programmée ?
5. Clans, rôle non vérifié : si Discord ne répond pas, la modification enregistre le rôle sans contrôle (`apps/bot/src/api/routes/dashboard/clans.ts:505`) alors que la création refuse (l. 434). Faut-il refuser dans les deux cas ?
6. Clans, paris ouverts : faut-il refuser la suppression d'un clan ou rembourser les paris ?
7. `stats/modules` : cette route admin est inaccessible et la fonction `fetchAdminModuleStats` (`apps/dashboard/src/lib/api/admin.ts:28`) n'est jamais appelée. Est-ce un oubli, ou peut-on la retirer ?
8. Score du staff : les rapports de tutorat doivent-ils compter pour la personne qui les écrit ou pour celle qu'ils concernent ?
9. Tournois : peut-on ajouter `tournament_updated` aux motifs de mise à jour en direct du bot (`LIVE_UPDATE_REASONS`) ? Sans lui, les pages de tournoi ne se rechargent pas seules.
