// Generated from `packages/shared/src/workflow/recipeTemplates.ts` by `scripts/workflow_from_shared.mjs`: do not edit.
import * as T from 'kotbo/workflow-texts';


/** Recette prête à l'emploi proposée à la création d'un workflow. */

/*
 * Chaque `build` ci-dessous annote explicitement son retour `(): Recipe`.
 * Sans cette annotation, TypeScript unifie les étapes du tableau `steps` en un
 * type commun où les clés absentes d'une étape deviennent `?: undefined`
 * (`role?: undefined` sur une étape SendMessage, par exemple). Cette forme n'est
 * plus assignable à `Record<string, ValueRef>`, dont l'index refuse `undefined`.
 * L'annotation force le contrôle étape par étape et fait disparaître le problème.
 * Invisible ici (le dashboard compile sans `strict`), mais bloquant pour le test
 * du bot qui relit ces modèles depuis leur source.
 */

export const RECIPE_TEMPLATES                   = [
  {
    id: 'welcome',
    icon: 'User',
    build: ()         => ({
      trigger: { type: 'OnMemberJoin' },
      steps: [
        {
          id: 'welcome-message',
          kind: 'action',
          action: 'SendMessage',
          values: {
            text: { from: 'text', template: T.RECIPE_WELCOME_TEXT },
            channel: { from: 'channel', channelId: '' },
          },
        },
        {
          id: 'welcome-role',
          kind: 'action',
          action: 'AddRole',
          values: {
            role: { from: 'role', roleId: '' },
            member: { from: 'context', path: 'member' },
          },
        },
      ],
    }),
  },
  {
    id: 'young-account',
    icon: 'Shield',
    build: ()         => ({
      trigger: { type: 'OnMemberJoin' },
      steps: [
        {
          id: 'young-check',
          kind: 'condition',
          match: 'all',
          tests: [
            { id: 'young-test', condition: 'member.accountAge', operator: 'lt', value: { from: 'number', value: 7 } },
          ],
          then: [
            {
              id: 'young-alert',
              kind: 'action',
              action: 'SendMessage',
              values: {
                text: { from: 'text', template: T.RECIPE_YOUNG_ACCOUNT_TEXT },
                channel: { from: 'channel', channelId: '' },
              },
            },
          ],
          otherwise: [],
        },
      ],
    }),
  },
  {
    id: 'anti-invite',
    icon: 'AlertTriangle',
    build: ()         => ({
      trigger: { type: 'OnMessageSend' },
      steps: [
        {
          id: 'invite-check',
          kind: 'condition',
          match: 'all',
          tests: [
            { id: 'invite-test', condition: 'message.contains', value: { from: 'text', template: 'discord.gg' } },
          ],
          then: [
            {
              id: 'invite-timeout',
              kind: 'action',
              action: 'TimeoutMember',
              values: {
                member: { from: 'context', path: 'member' },
                minutes: { from: 'number', value: 10 },
                reason: { from: 'text', template: T.RECIPE_ANTI_INVITE_REASON },
              },
            },
          ],
          otherwise: [],
        },
      ],
    }),
  },
  {
    id: 'level-reward',
    icon: 'Sparkles',
    build: ()         => ({
      trigger: { type: 'OnLevelUp' },
      steps: [
        {
          id: 'level-message',
          kind: 'action',
          action: 'SendMessage',
          values: {
            text: { from: 'text', template: T.RECIPE_LEVEL_REWARD_TEXT },
            channel: { from: 'channel', channelId: '' },
          },
        },
      ],
    }),
  },
  // Rôles par réaction emoji : deux workflows, l'un donne le rôle, l'autre le
  // retire quand la réaction part. Le message visé se règle sur le déclencheur.
  {
    id: 'reaction-role',
    icon: 'Smile',
    build: ()         => ({
      trigger: { type: 'OnReactionAdd' },
      steps: [
        {
          id: 'reaction-role-add',
          kind: 'action',
          action: 'AddRole',
          values: {
            role: { from: 'role', roleId: '' },
            member: { from: 'context', path: 'member' },
          },
        },
      ],
    }),
  },
  {
    id: 'reaction-role-remove',
    icon: 'Smile',
    build: ()         => ({
      trigger: { type: 'OnReactionRemove' },
      steps: [
        {
          id: 'reaction-role-drop',
          kind: 'action',
          action: 'RemoveRole',
          values: {
            role: { from: 'role', roleId: '' },
            member: { from: 'context', path: 'member' },
          },
        },
      ],
    }),
  },
  // Réputation : le membre remercié l'apprend en privé ; un palier se fête en
  // public une seule fois, « exactement » plutôt que « au moins ».
  {
    id: 'reputation-thanks-dm',
    icon: 'Heart',
    build: ()         => ({
      trigger: { type: 'OnReputationReceived' },
      steps: [
        {
          id: 'reputation-dm',
          kind: 'action',
          action: 'SendDM',
          values: {
            member: { from: 'context', path: 'member' },
            text: {
              from: 'text',
              template: T.RECIPE_REPUTATION_THANKS_DM_TEXT,
            },
          },
        },
      ],
    }),
  },
  {
    id: 'reputation-milestone',
    icon: 'Star',
    build: ()         => ({
      trigger: { type: 'OnReputationReceived' },
      steps: [
        {
          id: 'reputation-milestone-check',
          kind: 'condition',
          match: 'all',
          tests: [
            { id: 'reputation-milestone-test', condition: 'reputation.points', operator: 'eq', value: { from: 'number', value: 50 } },
          ],
          then: [
            {
              id: 'reputation-milestone-message',
              kind: 'action',
              action: 'SendMessage',
              values: {
                text: { from: 'text', template: T.RECIPE_REPUTATION_MILESTONE_TEXT },
                channel: { from: 'channel', channelId: '' },
              },
            },
          ],
          otherwise: [],
        },
      ],
    }),
  },
  {
    id: 'ticket-welcome',
    icon: 'TextBubble',
    build: ()         => ({
      trigger: { type: 'OnTicketCreated' },
      steps: [
        {
          id: 'ticket-message',
          kind: 'action',
          action: 'SendMessage',
          values: {
            text: {
              from: 'text',
              template: T.RECIPE_TICKET_WELCOME_TEXT,
            },
            channel: { from: 'context', path: 'channel' },
          },
        },
      ],
    }),
  },
  // ── Accueil et engagement ─────────────────────────────────────────────────
  {
    id: 'welcome-followup',
    icon: 'Send',
    build: ()         => ({
      trigger: { type: 'OnMemberJoin' },
      steps: [
        {
          id: 'followup-welcome',
          kind: 'action',
          action: 'SendMessage',
          values: {
            text: { from: 'text', template: T.RECIPE_WELCOME_FOLLOWUP_TEXT },
            channel: { from: 'channel', channelId: '' },
          },
        },
        { id: 'followup-wait', kind: 'wait', seconds: 86_400 },
        {
          id: 'followup-dm',
          kind: 'action',
          action: 'SendDM',
          values: {
            member: { from: 'context', path: 'member' },
            text: {
              from: 'text',
              template: T.RECIPE_WELCOME_FOLLOWUP_TEXT_2,
            },
          },
        },
      ],
    }),
  },
  {
    id: 'newcomer-role',
    icon: 'Clock',
    build: ()         => ({
      trigger: { type: 'OnMemberJoin' },
      steps: [
        {
          id: 'newcomer-role-add',
          kind: 'action',
          action: 'AddTemporaryRole',
          values: {
            role: { from: 'role', roleId: '' },
            member: { from: 'context', path: 'member' },
            minutes: { from: 'number', value: 10_080 },
          },
        },
      ],
    }),
  },
  {
    id: 'boost-thanks',
    icon: 'Gift',
    build: ()         => ({
      trigger: { type: 'OnMemberBoost' },
      steps: [
        {
          id: 'boost-message',
          kind: 'action',
          action: 'SendMessage',
          values: {
            text: { from: 'text', template: T.RECIPE_BOOST_THANKS_TEXT },
            channel: { from: 'channel', channelId: '' },
          },
        },
        {
          id: 'boost-role',
          kind: 'action',
          action: 'AddRole',
          values: {
            role: { from: 'role', roleId: '' },
            member: { from: 'context', path: 'member' },
          },
        },
        {
          id: 'boost-coins',
          kind: 'action',
          action: 'GiveCoins',
          values: {
            amount: { from: 'number', value: 500 },
            member: { from: 'context', path: 'member' },
          },
        },
      ],
    }),
  },
  {
    id: 'inactive-reminder',
    icon: 'Bell',
    build: ()         => ({
      trigger: { type: 'OnMemberInactive', config: { days: 30 } },
      steps: [
        {
          id: 'inactive-dm',
          kind: 'action',
          action: 'SendDM',
          values: {
            member: { from: 'context', path: 'member' },
            text: {
              from: 'text',
              template: T.RECIPE_INACTIVE_REMINDER_TEXT,
            },
          },
        },
      ],
    }),
  },
  {
    id: 'tenure-anniversary',
    icon: 'Calendar',
    build: ()         => ({
      trigger: { type: 'OnMemberTenure', config: { days: 365 } },
      steps: [
        {
          id: 'tenure-message',
          kind: 'action',
          action: 'SendMessage',
          values: {
            text: { from: 'text', template: T.RECIPE_TENURE_ANNIVERSARY_TEXT },
            channel: { from: 'channel', channelId: '' },
          },
        },
        {
          id: 'tenure-role',
          kind: 'action',
          action: 'AddRole',
          values: {
            role: { from: 'role', roleId: '' },
            member: { from: 'context', path: 'member' },
          },
        },
      ],
    }),
  },
  // ── Modération et sécurité ────────────────────────────────────────────────
  {
    // « Exactement » 50 : l'exclusion et le log ne partent qu'une fois par
    // heure, pas à chaque message suivant.
    id: 'anti-flood',
    icon: 'AlertTriangle',
    build: ()         => ({
      trigger: { type: 'OnMessageSend' },
      steps: [
        {
          id: 'flood-check',
          kind: 'condition',
          match: 'all',
          tests: [
            { id: 'flood-test', condition: 'member.runsThisHour', operator: 'eq', value: { from: 'number', value: 50 } },
          ],
          then: [
            {
              id: 'flood-timeout',
              kind: 'action',
              action: 'TimeoutMember',
              values: {
                member: { from: 'context', path: 'member' },
                minutes: { from: 'number', value: 10 },
                reason: { from: 'text', template: T.RECIPE_ANTI_FLOOD_REASON },
              },
            },
            {
              id: 'flood-log',
              kind: 'action',
              action: 'SendLogMessage',
              values: {
                text: { from: 'text', template: T.RECIPE_ANTI_FLOOD_TEXT },
              },
            },
          ],
          otherwise: [],
        },
      ],
    }),
  },
  {
    // Le score de risque compte aussi les sanctions des comptes liés : un
    // nouveau venu n'en a que s'il ressemble à un compte déjà sanctionné.
    id: 'suspicious-account',
    icon: 'Shield',
    build: ()         => ({
      trigger: { type: 'OnVerificationPassed' },
      steps: [
        {
          id: 'suspicious-check',
          kind: 'condition',
          match: 'all',
          tests: [
            { id: 'suspicious-test', condition: 'member.riskScore', operator: 'gte', value: { from: 'number', value: 50 } },
          ],
          then: [
            {
              id: 'suspicious-note',
              kind: 'action',
              action: 'AddMemberNote',
              values: {
                text: { from: 'text', template: T.RECIPE_SUSPICIOUS_ACCOUNT_TEXT },
                member: { from: 'context', path: 'member' },
              },
            },
            {
              id: 'suspicious-log',
              kind: 'action',
              action: 'SendLogMessage',
              values: {
                text: { from: 'text', template: T.RECIPE_SUSPICIOUS_ACCOUNT_TEXT_2 },
              },
            },
          ],
          otherwise: [],
        },
      ],
    }),
  },
  {
    id: 'warn-escalation',
    icon: 'AlertTriangle',
    build: ()         => ({
      trigger: { type: 'OnSanctionApplied' },
      steps: [
        {
          id: 'escalation-warn',
          kind: 'condition',
          match: 'all',
          tests: [{ id: 'escalation-warn-test', condition: 'sanction.isWarn' }],
          then: [
            {
              id: 'escalation-count',
              kind: 'action',
              action: 'AddToVariable',
              values: {
                amount: { from: 'number', value: 1 },
                name: { from: 'text', template: T.RECIPE_WARN_ESCALATION_NAME },
                member: { from: 'context', path: 'member' },
              },
            },
            {
              id: 'escalation-threshold',
              kind: 'condition',
              match: 'all',
              tests: [{
                id: 'escalation-threshold-test',
                condition: 'variable.member',
                name: T.RECIPE_WARN_ESCALATION_NAME,
                operator: 'gte',
                value: { from: 'number', value: 3 },
              }],
              then: [
                {
                  id: 'escalation-timeout',
                  kind: 'action',
                  action: 'TimeoutMember',
                  values: {
                    member: { from: 'context', path: 'member' },
                    minutes: { from: 'number', value: 1440 },
                    reason: { from: 'text', template: T.RECIPE_WARN_ESCALATION_REASON },
                  },
                },
                {
                  id: 'escalation-reset',
                  kind: 'action',
                  action: 'SetVariable',
                  values: {
                    name: { from: 'text', template: T.RECIPE_WARN_ESCALATION_NAME },
                    member: { from: 'context', path: 'member' },
                    amount: { from: 'number', value: 0 },
                  },
                },
              ],
              otherwise: [],
            },
          ],
          otherwise: [],
        },
      ],
    }),
  },
  {
    id: 'distress-ticket',
    icon: 'Heart',
    build: ()         => ({
      trigger: { type: 'OnAegisAlert' },
      steps: [
        {
          id: 'distress-check',
          kind: 'condition',
          match: 'all',
          tests: [{ id: 'distress-test', condition: 'aegis.isDistress' }],
          then: [
            {
              id: 'distress-ticket-open',
              kind: 'action',
              action: 'CreateTicket',
              values: {
                subject: { from: 'text', template: T.RECIPE_DISTRESS_TICKET_SUBJECT },
                member: { from: 'context', path: 'member' },
              },
            },
          ],
          otherwise: [],
        },
      ],
    }),
  },
  {
    id: 'conflict-slowmode',
    icon: 'Clock',
    build: ()         => ({
      trigger: { type: 'OnAegisAlert' },
      steps: [
        {
          id: 'conflict-check',
          kind: 'condition',
          match: 'all',
          tests: [{ id: 'conflict-test', condition: 'aegis.isConflict' }],
          then: [
            {
              id: 'conflict-slow',
              kind: 'action',
              action: 'SetSlowmode',
              values: {
                channel: { from: 'context', path: 'channel' },
                seconds: { from: 'number', value: 30 },
              },
            },
            { id: 'conflict-wait', kind: 'wait', seconds: 900 },
            {
              id: 'conflict-restore',
              kind: 'action',
              action: 'SetSlowmode',
              values: {
                channel: { from: 'context', path: 'channel' },
                seconds: { from: 'number', value: 0 },
              },
            },
          ],
          otherwise: [],
        },
      ],
    }),
  },
  // ── Salons et contenu ─────────────────────────────────────────────────────
  {
    id: 'auto-thread',
    icon: 'MessageSquare',
    build: ()         => ({
      trigger: { type: 'OnMessageSend' },
      steps: [
        {
          id: 'auto-thread-open',
          kind: 'action',
          action: 'CreateThread',
          values: {
            name: { from: 'text', template: T.RECIPE_AUTO_THREAD_NAME },
            channel: { from: 'context', path: 'channel' },
            message: { from: 'context', path: 'message' },
          },
        },
      ],
    }),
  },
  {
    // L'émoji est laissé à choisir, comme le salon et le rôle.
    id: 'introductions',
    icon: 'User',
    build: ()         => ({
      trigger: { type: 'OnMessageSend' },
      steps: [
        {
          id: 'introductions-react',
          kind: 'action',
          action: 'AddReaction',
          values: { message: { from: 'context', path: 'message' } },
        },
        {
          id: 'introductions-role',
          kind: 'action',
          action: 'AddRole',
          values: {
            role: { from: 'role', roleId: '' },
            member: { from: 'context', path: 'member' },
          },
        },
      ],
    }),
  },
  {
    id: 'weekly-reminder',
    icon: 'Calendar',
    build: ()         => ({
      trigger: { type: 'OnSchedule', config: { cron: '0 9 * * 1' } },
      steps: [
        {
          id: 'weekly-message',
          kind: 'action',
          action: 'SendMessage',
          values: {
            text: { from: 'text', template: T.RECIPE_WEEKLY_REMINDER_TEXT },
            channel: { from: 'channel', channelId: '' },
          },
        },
      ],
    }),
  },
  // Inscription par bouton : l'annonce pose les boutons chaque semaine, le
  // second modèle donne ou retire le rôle des inscrits selon la clé cliquée.
  // Les clés des boutons et celles du filtre doivent rester identiques.
  {
    id: 'button-signup-post',
    icon: 'Calendar',
    build: ()         => ({
      trigger: { type: 'OnSchedule', config: { cron: '0 18 * * 1' } },
      steps: [
        {
          id: 'signup-post',
          kind: 'action',
          action: 'SendEmbed',
          values: {
            title: { from: 'text', template: T.RECIPE_BUTTON_SIGNUP_POST_TITLE },
            description: { from: 'text', template: T.RECIPE_BUTTON_SIGNUP_POST_DESCRIPTION },
            channel: { from: 'channel', channelId: '' },
            buttons: {
              from: 'text',
              template: T.RECIPE_BUTTON_SIGNUP_POST_BUTTONS,
            },
          },
        },
      ],
    }),
  },
  {
    id: 'button-signup',
    icon: 'UserPlus',
    build: ()         => ({
      trigger: { type: 'OnButtonClick', config: { buttonKeys: 'inscription, desinscription' } },
      steps: [
        {
          id: 'signup-check',
          kind: 'condition',
          match: 'all',
          tests: [
            { id: 'signup-test', condition: 'button.is', value: { from: 'text', template: 'inscription' } },
          ],
          then: [
            {
              id: 'signup-add',
              kind: 'action',
              action: 'AddRole',
              values: {
                role: { from: 'role', roleId: '' },
                member: { from: 'context', path: 'member' },
              },
            },
          ],
          otherwise: [
            {
              id: 'signup-remove',
              kind: 'action',
              action: 'RemoveRole',
              values: {
                role: { from: 'role', roleId: '' },
                member: { from: 'context', path: 'member' },
              },
            },
          ],
        },
      ],
    }),
  },
  // Un workflow n'a qu'un déclencheur : la fermeture et la réouverture sont
  // deux modèles, à régler sur le même salon.
  {
    id: 'night-lock',
    icon: 'Lock',
    build: ()         => ({
      trigger: { type: 'OnSchedule', config: { cron: '0 23 * * *' } },
      steps: [
        { id: 'night-lock-channel', kind: 'action', action: 'LockChannel', values: { channel: { from: 'channel', channelId: '' } } },
      ],
    }),
  },
  {
    id: 'morning-unlock',
    icon: 'Lock',
    build: ()         => ({
      trigger: { type: 'OnSchedule', config: { cron: '0 8 * * *' } },
      steps: [
        { id: 'morning-unlock-channel', kind: 'action', action: 'UnlockChannel', values: { channel: { from: 'channel', channelId: '' } } },
      ],
    }),
  },
  // ── Tickets et suggestions ────────────────────────────────────────────────
  {
    id: 'ticket-low-rating',
    icon: 'AlertTriangle',
    build: ()         => ({
      trigger: { type: 'OnTicketRated' },
      steps: [
        {
          id: 'low-rating-check',
          kind: 'condition',
          match: 'all',
          tests: [
            { id: 'low-rating-test', condition: 'ticket.rating', operator: 'lte', value: { from: 'number', value: 2 } },
          ],
          then: [
            {
              id: 'low-rating-log',
              kind: 'action',
              action: 'SendLogMessage',
              values: {
                text: { from: 'text', template: T.RECIPE_TICKET_LOW_RATING_TEXT },
              },
            },
          ],
          otherwise: [],
        },
      ],
    }),
  },
  {
    id: 'suggestion-approved',
    icon: 'Star',
    build: ()         => ({
      trigger: { type: 'OnSuggestionResolved' },
      steps: [
        {
          id: 'approved-check',
          kind: 'condition',
          match: 'all',
          tests: [{ id: 'approved-test', condition: 'suggestion.isApproved' }],
          then: [
            {
              id: 'approved-dm',
              kind: 'action',
              action: 'SendDM',
              values: {
                member: { from: 'context', path: 'member' },
                text: { from: 'text', template: T.RECIPE_SUGGESTION_APPROVED_TEXT },
              },
            },
            {
              id: 'approved-coins',
              kind: 'action',
              action: 'GiveCoins',
              values: {
                amount: { from: 'number', value: 100 },
                member: { from: 'context', path: 'member' },
              },
            },
          ],
          otherwise: [],
        },
      ],
    }),
  },
  {
    // Réponse automatique : le délai évite qu'un mot courant inonde le salon.
    id: 'keyword-reply',
    icon: 'MessageSquare',
    build: ()         => ({
      trigger: { type: 'OnMessageSend' },
      steps: [
        {
          id: 'keyword-check',
          kind: 'condition',
          match: 'all',
          tests: [{ id: 'keyword-test', condition: 'message.contains', value: { from: 'text', template: T.RECIPE_KEYWORD_REPLY_VALUE } }],
          then: [
            { id: 'keyword-cooldown', kind: 'cooldown', seconds: 60, scope: 'channel' },
            {
              id: 'keyword-answer',
              kind: 'action',
              action: 'ReplyToMessage',
              values: {
                message: { from: 'context', path: 'message' },
                text: { from: 'text', template: T.RECIPE_KEYWORD_REPLY_TEXT },
              },
            },
          ],
          otherwise: [],
        },
      ],
    }),
  },
  {
    // Le salon se choisit sur le déclencheur : laissé vide, la validation
    // prévient que tout le serveur serait concerné.
    id: 'ephemeral-messages',
    icon: 'Trash',
    build: ()         => ({
      trigger: { type: 'OnMessageSend' },
      steps: [
        { id: 'ephemeral-wait', kind: 'wait', seconds: 3600 },
        {
          id: 'ephemeral-delete',
          kind: 'action',
          action: 'DeleteMessage',
          values: { message: { from: 'context', path: 'message' } },
        },
      ],
    }),
  },
];
