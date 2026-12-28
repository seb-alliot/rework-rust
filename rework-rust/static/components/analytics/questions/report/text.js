// The report of a question as text.
import { COLON, labeled } from 'kotbo/labeled';

/**
 * The report as text, to paste or send in a channel: channels and members are Discord
 * mentions there. `scope`: the mentions that narrow the report.
 */
export function reportToText(title, report, scope = []) {
  // The longest first: `#general-fr` mustn't be taken for `#general`.
  const refs = Object.entries(report.refs ?? {}).sort(([a], [b]) => b.length - a.length);
  const mentioned = (line) => refs.reduce((text, [name, mention]) => text.replaceAll(name, () => mention), line);
  const lines = [title, ...(scope.length ? [scope.join(' · ')] : []), ''];
  if (report.headline) lines.push(`${report.headline.label} : ${report.headline.value}${report.headline.sub ? ` (${report.headline.sub})` : ''}`);
  for (const line of report.insights ?? []) lines.push(`- ${mentioned(line)}`);
  for (const f of report.facts) lines.push(`${f.label} : ${f.value}${f.sub ? ` (${f.sub})` : ''}`);
  for (const section of report.lists.filter((l) => l.items.length)) {
    lines.push('', `${section.title}${COLON}`);
    section.items.forEach((it, i) => lines.push(`${i + 1}. ${labeled(it.mention ?? it.label, it.value)}`));
  }
  return lines.join('\n').trim();
}
