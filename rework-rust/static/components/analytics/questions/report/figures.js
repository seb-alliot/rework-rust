// The words, the figures and the lines the reports of a question are made of.

/** `value` against `previous`, in percent; null when there was nothing before. */
export function relativeDelta(value, previous) {
  if (previous === 0) return value === 0 ? 0 : null;
  return ((value - previous) / previous) * 100;
}

/** `texts`: those of the page, by key. */
export function figuresOf(texts) {
  const lang = document.documentElement.lang || undefined;
  const t = (key, values = {}) => (texts[key] ?? key).replace(/\{(\w+)\}/g, (_, name) => values[name] ?? '');
  const fmtNumber = (value) => value.toLocaleString(lang);
  const fmtPct = (value, digits = 1) => t('percent', { n: value.toLocaleString(lang, { maximumFractionDigits: digits }) });
  /** `40 s`, `12 min`, `3 h 05` or `3 h`. */
  function fmtDuration(seconds) {
    if (seconds === null || seconds === undefined) return '–';
    const whole = Math.max(0, Math.round(seconds));
    if (whole < 60) return t('anx_unit_seconds', { count: fmtNumber(whole) });
    if (whole < 3600) return t('anx_unit_minutes', { count: fmtNumber(Math.round(whole / 60)) });
    const left = Math.round((whole % 3600) / 60);
    return left ? t('anx_unit_hours_minutes', { hours: fmtNumber(Math.floor(whole / 3600)), minutes: String(left).padStart(2, '0') }) : t('anx_unit_hours', { count: fmtNumber(Math.floor(whole / 3600)) });
  }
  const scoreLabel = (score) => t(score >= 80 ? 'pulse_score_excellent' : score >= 60 ? 'pulse_score_good' : score >= 40 ? 'pulse_score_average' : score >= 20 ? 'pulse_score_weak' : 'pulse_score_critical');
  const DIMENSIONS = [['activityScore', 'pulse_sub_activity'], ['engagementScore', 'pulse_sub_engagement'], ['growthScore', 'pulse_sub_growth'], ['moderationScore', 'pulse_sub_moderation'], ['healthScore', 'pulse_sub_health']].map(([field, key]) => ({ field, label: () => t(key) }));

  const minutes = (value) => (value >= 60 ? t('anx_unit_hours', { count: fmtNumber(Math.round(value / 60)) }) : t('anx_unit_minutes', { count: fmtNumber(Math.round(value)) }));
  const num = (value) => fmtNumber(Math.round(value));
  const pctOrDash = (value) => (value === null ? '–' : fmtPct(value));
  const day = (key) => new Date(`${key}T12:00:00`).toLocaleDateString(lang, { weekday: 'long', day: 'numeric', month: 'long' });

  /** « Previous period: 1,200 · +12 % » */
  function versus(value, previous, format = num) {
    const delta = relativeDelta(value, previous);
    const trend = delta === null ? '' : ` · ${delta > 0 ? '+' : ''}${fmtNumber(Math.round(delta))} %`;
    return `${t('anx_previous_period', { value: format(previous) })}${trend}`;
  }

  /** « X up by 12 % »; nothing when the previous period is empty. */
  function trend(label, value, previous) {
    const delta = relativeDelta(value, previous);
    if (delta === null) return [];
    return [Math.abs(delta) < 3 ? t('anx_ins_trend_flat', { label }) : t(delta > 0 ? 'anx_ins_trend_up' : 'anx_ins_trend_down', { label, pct: fmtNumber(Math.round(Math.abs(delta))) })];
  }

  const fact = (label, value, sub) => ({ label, value: typeof value === 'number' ? num(value) : value, sub });
  const compared = (label, value, previous, format = num) => ({ label, value: format(value), sub: versus(value, previous, format) });
  const list = (title, items) => ({ title, items });
  const item = (id, label, value, sub) => ({ id, label, value: typeof value === 'number' ? num(value) : value, sub });
  const member = (id, name, value, sub) => ({
    ...item(id, name ?? t('an_member_fallback'), value, sub),
    mention: `<@${id}>`,
    open: { kind: 'member', id, name },
  });
  const channel = (id, name, value, sub) => ({
    ...item(id, `#${name ?? id}`, value, sub),
    mention: `<#${id}>`,
    open: { kind: 'channel', id, name },
  });
  const empty = (note) => ({ facts: [], lists: [], note });
  const required = (data) => {
    if (!data) throw new Error(t('an_error_generic'));
    return data;
  };

  const metricLabel = (metric) =>
    ({
      messages: t('anx_kpi_messages'), voiceMinutes: t('anx_alert_m_voice'), activeMembers: t('anx_kpi_active_members'),
      joined: t('anx_live_joins'), left: t('anx_growth_left'), netJoins: t('anx_metric_net_joins'),
    })[metric];

  return {
    t, fmtNumber, fmtPct, fmtDuration, scoreLabel, DIMENSIONS, minutes, num, pctOrDash, day, versus, trend,
    fact, compared, list, item, member, channel, empty, required, metricLabel,
  };
}
