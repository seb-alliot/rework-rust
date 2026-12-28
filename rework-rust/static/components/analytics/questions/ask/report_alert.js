// What the report offers to who asked to be told: an alert, already filled in.
import { openPage } from 'kotbo/show';
import { el } from './elements.js';

const DRAFT_KEY = 'kotbo:alert-draft';

/** The offer of the report, null without one; `leaves` runs before its page opens. */
export function alertOf({ parsed, channel, question }, { asked, t, leaves }) {
  const rule = asked.mayAlert ? parsed.alert : null;
  if (!rule) return null;
  const isShare = rule.condition === 'drop_pct' || rule.condition === 'rise_pct';
  const metrics = { messages: 'anx_metric_messages', activeMembers: 'anx_alert_m_active', voiceMinutes: 'anx_alert_m_voice', joins: 'anx_live_joins', leaves: 'anx_growth_left', netJoins: 'anx_metric_net_joins', sanctions: 'anx_fact_sanctions', unansweredRate: 'anx_resp_unanswered' };
  const conditions = { drop_pct: 'anx_alert_c_drop', rise_pct: 'anx_alert_c_rise', above: 'anx_alert_c_above', below: 'anx_alert_c_below' };
  const windows = { hour: 'anx_alert_w_hour', day: 'anx_alert_w_day', week: 'anx_alert_w_week' };
  const sentence = t('anx_alert_sentence', {
    metric: t(metrics[rule.metric]).toLowerCase(),
    where: channel ? ` ${t('anx_alert_in', { channel: `#${channel.name}` })}` : '',
    condition: t(conditions[rule.condition]).toLowerCase(),
    threshold: `${rule.threshold}${isShare ? ' %' : ''}`,
    window: t(windows[rule.window]).toLowerCase(),
  });
  const button = el('button', 'btn btn-primary btn-md', t('anx_ask_alert_go'));
  button.type = 'button';
  // The form of the alerts opens already filled (`alert_rules.js`).
  button.addEventListener('click', () => {
    try { sessionStorage.setItem(DRAFT_KEY, JSON.stringify({ name: question.slice(0, 60), ...rule, channelId: channel?.id ?? null })); } catch { /* storage refused: the form opens empty */ }
    leaves();
    openPage(asked.views.find((view) => view.id === 'alerts').href);
  });
  return el('div', 'ask-report__alert', el('div', '', el('strong', '', t('anx_ask_alert_title')), sentence, el('small', '', t('anx_ask_alert_hint'))), button);
}
