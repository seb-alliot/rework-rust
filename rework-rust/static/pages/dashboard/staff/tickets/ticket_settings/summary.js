// What follows several fields: the badges of the sections, what a member still lacks to
// open a ticket, and the kinds offered on the web.
import { fieldOf, fill, form, kindRows, root, texts, value } from './shown.js';

/** Whether the server has the key its automatic answers need. */
const hasKey = () => form.querySelector('[data-auto-reply]').dataset.hasKey === 'true';

export function drawBadges() {
  const { active } = texts;
  const quotas = [value('ticketQuotaOpenEnabled'), value('ticketQuotaCooldownEnabled'), value('ticketQuotaPeriodEnabled'), value('ticketQuotaStaffLoadMode') !== 'OFF', value('ticketQuotaReopenEnabled')].filter(Boolean).length;
  const count = kindRows().length;
  const badges = {
    gatekeeping: value('ticketLockUntilClaim') || value('ticketApprovalEnabled') ? active : '',
    quotas: quotas > 1 ? fill(texts.activeMany, { count: quotas }) : quotas === 1 ? texts.activeOne : '',
    sla: Number(value('ticketSlaFirstResponseMinutes')) || Number(value('ticketSlaResolutionHours')) ? active : '',
    inactivity: value('ticketInactivityEnabled') || value('ticketStaffReminderEnabled') ? active : '',
    hours: openDays().length ? active : '',
    ai: value('ticketAiEnabled') || (hasKey() && value('ticketAiAutoReplyEnabled')) ? active : '',
    kb: value('ticketKbSuggestEnabled') ? active : '',
    recording: value('ticketRecordingNoticeEnabled') ? active : '',
    satisfaction: value('ticketSatisfactionCommentEnabled') || value('ticketSatisfactionLogChannelId') ? active : '',
    archive: value('ticketArchiveCategoryId') || value('ticketHistoryPanelEnabled') ? active : '',
    external: value('ticketWebFormEnabled') || value('ticketInboundEmailEnabled') ? active : '',
    types: String(count),
  };
  for (const badge of root.querySelectorAll('[data-badge-of]')) {
    const shown = badges[badge.dataset.badgeOf] ?? '';
    badge.textContent = shown;
    badge.hidden = !shown;
  }
  form.querySelector('[data-types-desc]').textContent = fill(texts.typesDesc, { count });
}

export function drawStatus() {
  const steps = [...root.querySelectorAll('[data-step]')];
  let done = 0;
  for (const step of steps) {
    const isDone = Boolean(value(step.dataset.step));
    done += isDone;
    step.querySelector('[data-done]').hidden = !isDone;
    step.querySelector('[data-todo]').hidden = isDone;
  }
  const isReady = done === steps.length;
  root.querySelector('[data-status-title]').textContent = isReady ? texts.ready : texts.notReady;
  const count = root.querySelector('[data-status-count]');
  count.textContent = fill(texts.progress, { done, total: steps.length });
  count.classList.toggle('is-ready', isReady);
  const bar = root.querySelector('[data-status-bar]');
  bar.style.setProperty('--done', `${(done / steps.length) * 100}%`);
  bar.classList.toggle('is-ready', isReady);
  bar.parentElement.setAttribute('aria-valuenow', String(done));
  const send = root.querySelector('[data-sends-main-panel]');
  send.disabled = !value('ticketChannelId');
  send.title = send.disabled ? send.dataset.reason : '';
}

const openDays = () => [...form.querySelectorAll('[data-opens-day]:checked')];

export function drawDependents() {
  form.querySelector('[data-sla-alerts]').hidden = !Number(value('ticketSlaFirstResponseMinutes')) && !Number(value('ticketSlaResolutionHours'));
  form.querySelector('[data-out-of-hours]').hidden = !openDays().length;
  const reply = form.querySelector('[data-auto-reply]');
  const toggle = reply.querySelector('.toggle');
  // The server turns it off with the key.
  toggle.disabled = !hasKey();
  if (toggle.disabled) toggle.checked = false;
  reply.querySelector('.settings-row__description').textContent = toggle.disabled ? texts.autoNeedsKey : texts.autoReply;
}

/** The kinds the web form offers, as they are written now. */
export function drawWebKinds() {
  const list = form.querySelector('[data-web-types]');
  const rows = kindRows();
  const template = form.querySelector('template[data-web-type]').content;
  while (list.children.length > rows.length) list.lastElementChild.remove();
  while (list.children.length < rows.length) list.append(template.firstElementChild.cloneNode(true));
  rows.forEach((row, at) => {
    const line = list.children[at];
    const label = fieldOf(row, 'label').value;
    // Kept for some roles, it is never offered to a visitor nobody knows.
    const isKept = fieldOf(row, 'openerRoleIds').selectedOptions.length > 0;
    line.querySelector('.settings-row__label').textContent = label;
    const description = line.querySelector('.settings-row__description');
    description.textContent = isKept ? texts.webRestricted : '';
    description.hidden = !isKept;
    const toggle = line.querySelector('.toggle');
    toggle.setAttribute('aria-label', label);
    toggle.disabled = isKept;
    toggle.checked = !isKept && fieldOf(row, 'webEnabled').checked;
  });
}
