// The blocks one can add to a graph, and how their categories look.
import { NODE_CATALOG, isNodeAvailable } from '../../../../../shared/workflow/catalog.js';
import { isModulePaused } from '../../../../../shared/workflow/modules.js';
import { text } from '../dom.js';

/** `OFFERED_NODE_CATALOG`: none of a paused module. */
export const OFFERED_NODE_CATALOG = NODE_CATALOG.filter((def) => isNodeAvailable(def.type, isModulePaused));

export const CATEGORIES = ['trigger', 'flow', 'action', 'data', 'logic'];
export const CATEGORY_LABELS = () => ({
  trigger: text.wf_palette_trigger,
  flow: text.wf_palette_flow,
  action: text.wf_palette_action,
  data: text.wf_palette_data,
  logic: text.wf_palette_logic,
});
export const CATEGORY_ICONS = { trigger: 'sparkles', flow: 'git-branch', action: 'send', data: 'grid', logic: 'code' };
export const CATEGORY_ACCENT = { trigger: '#ef4444', flow: '#eab308', action: '#10b981', data: '#0ea5e9', logic: '#a855f7' };

/** Past this many cards, the execution wires stop moving: each one repaints. */
export const ANIMATED_EDGE_NODE_LIMIT = 20;
