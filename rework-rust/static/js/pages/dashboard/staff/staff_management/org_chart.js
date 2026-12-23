// The chart of `pages/dashboard/staff/staff_management.html`, as `OrgChart.svelte`
// shows it: three organisations and three layouts of the same cards, both kept
// on this browser; « Réorganiser » drags poles, grades and members, each move
// also in the menu of what moves; the exports of what is shown.
import { confirms, notices } from 'kotbo/notices';
import { canAttach, moveGrade, moveHierarchy, moveMember, siblingsOf } from 'kotbo/staff-moves';
import { downloadSheet } from 'kotbo/xlsx';

const chart = document.querySelector('[data-org-chart]');
if (chart) {
  const texts = chart.dataset;
  const server = chart.dataset.server;
  const { poles: schema, memberPoles } = JSON.parse(chart.dataset.poles);
  const poles = schema.map((pole) => ({ ...pole, parent: pole.parent ?? null }));
  const grades = JSON.parse(chart.dataset.order).map((grade) => ({ ...grade, pole: grade.pole ?? '' }));
  const movesGrades = chart.dataset.movesGrades === 'true';
  const movesMembers = chart.dataset.movesMembers === 'true';
  const filled = (text, values) => text.replace(/\{(\w+)\}/g, (_, name) => values[name] ?? '');

  // ── What is shown ──
  const TYPE = 'kotbo:orgchart:type';
  const LAYOUT = 'kotbo:orgchart:layout';
  const remembered = (key, allowed, usual) => {
    try {
      const value = localStorage.getItem(key);
      return allowed.includes(value) ? value : usual;
    } catch {
      return usual;
    }
  };
  const remember = (key, value) => {
    try {
      localStorage.setItem(key, value);
    } catch {
      // Storage blocked: the choice holds for this visit.
    }
  };
  // On a phone, a wide tree reads badly: the outline comes first.
  const narrow = matchMedia('(max-width: 640px)').matches;
  let type = remembered(TYPE, ['hierarchy', 'teams', 'grades'], 'hierarchy');
  let layout = remembered(LAYOUT, ['tree', 'horizontal', 'outline'], narrow ? 'outline' : 'tree');
  let editing = false;
  const trees = [...chart.querySelectorAll('[data-tree]')];
  const tree = () => trees.find((each) => each.dataset.tree === type);
  const editButton = chart.querySelector('[data-edits]');
  const help = chart.querySelector('[data-help]');

  const canMovePoles = () => movesGrades && type === 'hierarchy';
  const canMoveGrades = () => movesGrades && type !== 'grades';
  const canEditView = () => canMovePoles() || canMoveGrades() || movesMembers;

  function show() {
    for (const each of trees) {
      each.hidden = each.dataset.tree !== type;
      each.className = `org-tree org-tree--${layout}`;
    }
    for (const button of chart.querySelectorAll('[data-type]')) button.toggleAttribute('aria-current', button.dataset.type === type);
    for (const button of chart.querySelectorAll('[data-layout]')) button.toggleAttribute('aria-current', button.dataset.layout === layout);
    if (!canEditView()) editing = false;
    chart.classList.toggle('is-editing', editing);
    if (editButton) {
      editButton.disabled = !canEditView();
      editButton.classList.toggle('btn-primary', editing);
      editButton.classList.toggle('btn-secondary', !editing);
      editButton.querySelector('[data-on]').hidden = !editing;
      editButton.querySelector('[data-off]').hidden = editing;
    }
    help.hidden = !editing;
    for (const part of help.children) part.hidden = part.dataset.for !== type;
    // The arrows of a pole's menu follow the way its siblings are laid.
    for (const use of chart.querySelectorAll('[data-does="before"] use, [data-does="after"] use')) {
      const before = use.closest('[data-does]').dataset.does === 'before';
      const icon = layout === 'tree' ? (before ? 'arrow-left' : 'arrow-right') : (before ? 'arrow-up' : 'arrow-down');
      use.setAttribute('href', use.getAttribute('href').replace(/#.*/, `#${icon}`));
    }
    const shown = tree();
    for (const card of shown.querySelectorAll('[data-card="pole"]')) card.draggable = editing && canMovePoles();
    for (const section of shown.querySelectorAll('.org-section')) section.draggable = editing && canMoveGrades() && !!section.dataset.grade;
    for (const member of shown.querySelectorAll('[data-member]')) member.draggable = editing && movesMembers;
    for (const movable of shown.querySelectorAll('[draggable]')) movable.classList.toggle('is-movable', movable.draggable);
  }
  chart.addEventListener('click', (event) => {
    const picked = event.target.closest('[data-type], [data-layout]');
    if (picked?.dataset.type) remember(TYPE, (type = picked.dataset.type));
    else if (picked) remember(LAYOUT, (layout = picked.dataset.layout));
    else if (event.target.closest('[data-edits]')) editing = !editing;
    else return;
    show();
  });
  // While reorganising, a member is moved, not opened.
  chart.addEventListener('click', (event) => {
    if (editing && event.target.closest('.org-member')) event.preventDefault();
  });
  show();

  // ── Moves ──
  async function saved(move) {
    try {
      if (!(await move())) return;
    } catch {
      notices.error(texts.failedText);
    }
    location.reload();
  }
  const parentOf = (id) => poles.find((pole) => pole.id === id)?.parent ?? null;
  const poleOf = (id) => poles.find((pole) => pole.id === id);
  const gradeName = (pole, grade) => poleOf(pole)?.grades.find((each) => each.id === grade)?.name ?? '';
  const memberOf = (item) => {
    const section = item.closest('.org-section');
    return { id: item.dataset.member, name: item.dataset.name, pole: section.dataset.pole, grade: section.dataset.grade };
  };

  function movePole(id, card, position) {
    if (card.dataset.card === 'chief') return moveHierarchy(server, poles, id, null);
    const target = card.dataset.id;
    if (position === 'inside') return moveHierarchy(server, poles, id, target);
    const parent = parentOf(target);
    const order = siblingsOf(poles, parent).filter((sibling) => sibling !== id);
    const before = position === 'before' ? target : order[order.indexOf(target) + 1];
    return moveHierarchy(server, poles, id, parent, before);
  }
  const moveGradeTo = (grade, target) => moveGrade(server, grades, grade, target);
  async function moveMemberTo(member, pole, grade) {
    const name = gradeName(pole, grade);
    const impacts = [texts.impactRolesText, ...((memberPoles[member.id] ?? 0) > 1 ? [texts.impactPolesText] : [])];
    if (!await confirms({
      title: filled(texts.confirmMoveText, { name: member.name, grade: name }),
      impacts,
      confirmLabel: texts.confirmMoveLabel,
      tone: 'warning',
    })) return false;
    await moveMember(server, member.id, member.pole, pole, name);
    return true;
  }

  // ── Dragging ──
  let dragged = null;
  let over = null;
  const clear = () => {
    for (const marked of chart.querySelectorAll('.drop-before, .drop-inside, .drop-after, .is-dragged')) marked.classList.remove('drop-before', 'drop-inside', 'drop-after', 'is-dragged');
  };
  const end = () => {
    dragged = null;
    over = null;
    clear();
  };

  chart.addEventListener('dragstart', (event) => {
    const item = event.target.closest('[draggable="true"]');
    if (!editing || !item) return;
    event.stopPropagation();
    event.dataTransfer.setData('text/plain', item.dataset.id ?? item.dataset.section ?? item.dataset.member);
    event.dataTransfer.effectAllowed = 'move';
    item.classList.add('is-dragged');
    dragged = item.dataset.member ? { kind: 'member', ...memberOf(item) }
      : item.classList.contains('org-section') ? { kind: 'grade', id: item.dataset.grade, pole: item.dataset.pole }
      : { kind: 'pole', id: item.dataset.id };
  });
  chart.addEventListener('dragend', end);

  /** At its edges: beside it. In its middle: inside it. The axis follows the siblings. */
  function position(event, card) {
    const box = card.getBoundingClientRect();
    const ratio = layout === 'tree' ? (event.clientX - box.left) / box.width : (event.clientY - box.top) / box.height;
    return ratio < 0.25 ? 'before' : ratio > 0.75 ? 'after' : 'inside';
  }
  function cardTarget(event, card) {
    const kind = card.dataset.card;
    if (dragged.kind === 'grade') return kind === 'pole' && card.dataset.id !== dragged.pole ? 'inside' : null;
    if (dragged.kind !== 'pole' || card.dataset.id === dragged.id) return null;
    if (kind === 'chief') return 'inside';
    if (kind !== 'pole') return null;
    const at = position(event, card);
    const parent = at === 'inside' ? card.dataset.id : parentOf(card.dataset.id);
    return canAttach(poles, dragged.id, parent) ? at : null;
  }
  const sectionAccepts = (section) => {
    const { grade, pole } = section.dataset;
    if (!grade) return false;
    if (dragged.kind === 'member') return grade !== dragged.grade || pole !== dragged.pole;
    return dragged.kind === 'grade' && grade !== dragged.id;
  };

  chart.addEventListener('dragover', (event) => {
    if (!dragged) return;
    const section = event.target.closest('.org-section');
    const card = event.target.closest('.org-card');
    clear();
    chart.querySelector(`[data-member="${dragged.id}"], [data-grade="${dragged.id}"].org-section, [data-card][data-id="${dragged.id}"]`)?.classList.add('is-dragged');
    over = null;
    if (section && sectionAccepts(section)) {
      event.preventDefault();
      section.classList.add('drop-inside');
      over = { section };
    } else if (card && dragged.kind !== 'member') {
      const at = cardTarget(event, card);
      if (!at) return;
      event.preventDefault();
      card.classList.add(`drop-${at}`);
      over = { card, at };
    }
  });
  chart.addEventListener('drop', (event) => {
    event.preventDefault();
    const moved = dragged;
    const target = over;
    end();
    if (!moved || !target) return;
    if (moved.kind === 'member' && target.section) {
      saved(() => moveMemberTo(moved, target.section.dataset.pole, target.section.dataset.grade));
    } else if (moved.kind === 'grade' && target.section) {
      saved(() => moveGradeTo(moved.id, { before: target.section.dataset.grade, pole: target.section.dataset.pole }));
    } else if (moved.kind === 'grade' && target.card) {
      saved(() => moveGradeTo(moved.id, { pole: target.card.dataset.id }));
    } else if (moved.kind === 'pole' && target.card) {
      saved(() => movePole(moved.id, target.card, target.at));
    }
  });

  // ── The same moves from a menu ──
  const dialog = document.getElementById('org-move');
  const picker = dialog.querySelector('form');
  const list = picker.querySelector('select');
  let picked = null;

  function open(what) {
    picked = what;
    const option = (value, label) => new Option(label, value);
    let options = [];
    let field;
    if (what.kind === 'pole') {
      field = texts.poleText;
      options = [option('top', texts.topText), ...poles.filter((pole) => canAttach(poles, what.id, pole.id)).map((pole) => option(pole.id, pole.name))];
    } else if (what.kind === 'grade') {
      field = texts.targetText;
      options = poles.filter((pole) => pole.id !== what.pole).map((pole) => option(pole.id, pole.name));
    } else {
      field = texts.gradeText;
      options = poles.flatMap((pole) => pole.grades
        .filter((grade) => !(pole.id === what.pole && grade.id === what.grade))
        .map((grade) => option(`${pole.id}:${grade.id}`, `${pole.name} / ${grade.name}`)));
    }
    list.replaceChildren(new Option('', ''), ...options);
    dialog.querySelector('.modal__title').textContent = filled(texts.titleText, { name: what.name });
    dialog.querySelector('.field__label').textContent = field;
    dialog.showModal();
  }
  picker.addEventListener('submit', (event) => {
    event.preventDefault();
    const what = picked;
    const choice = list.value;
    dialog.close();
    if (!what || !choice) return;
    if (what.kind === 'pole') saved(() => moveHierarchy(server, poles, what.id, choice === 'top' ? null : choice));
    else if (what.kind === 'grade') saved(() => moveGradeTo(what.id, { pole: choice }));
    else {
      const [pole, grade] = choice.split(':');
      saved(() => moveMemberTo(what, pole, grade));
    }
  });

  /** One step up or down among its siblings. */
  function nudge(id, direction) {
    const parent = parentOf(id);
    const order = siblingsOf(poles, parent);
    const index = order.indexOf(id);
    if (direction < 0 ? index === 0 : index === order.length - 1) return;
    saved(() => moveHierarchy(server, poles, id, parent, order[direction < 0 ? index - 1 : index + 2]));
  }

  chart.addEventListener('click', (event) => {
    const step = event.target.closest('[data-does]');
    if (!step) return;
    step.closest('[popover]')?.hidePopover();
    const item = step.closest('[data-member]');
    const section = step.closest('.org-section');
    const card = step.closest('.org-card');
    const does = step.dataset.does;
    if (does === 'member') open({ kind: 'member', ...memberOf(item) });
    else if (does === 'grade') open({ kind: 'grade', id: section.dataset.grade, pole: section.dataset.pole, name: section.querySelector('h4').textContent });
    else if (does === 'attach') open({ kind: 'pole', id: card.dataset.id, name: card.querySelector('h3').textContent });
    else nudge(card.dataset.id, does === 'before' ? -1 : 1);
  });

  // ── Exports ──
  const exportsMenu = chart.querySelector('#org-export');
  chart.addEventListener('click', async (event) => {
    const asked = event.target.closest('[data-exports]');
    if (!asked) return;
    exportsMenu.hidePopover();
    const { rows, file, sheet } = JSON.parse(chart.dataset.rows);
    try {
      if (asked.dataset.exports === 'xlsx') downloadSheet(file, sheet, rows);
      else {
        const drawn = drawing(cardsOf(tree()), layout, texts.noMemberText);
        if (asked.dataset.exports === 'svg') save(new Blob([drawn.source], { type: 'image/svg+xml;charset=utf-8' }), `${safeName(file)}.svg`);
        else await savePng(drawn, file);
      }
    } catch {
      notices.error(texts.exportFailedText);
    }
  });
}

/** The cards of a tree as it is drawn, with their children. */
function cardsOf(list) {
  return [...list.children].map((branch) => {
    const card = branch.querySelector(':scope > .org-card');
    return {
      title: card.querySelector('h3').textContent,
      subtitle: card.querySelector('.org-card__titles p')?.textContent || card.querySelector('.org-card__lead b')?.textContent || '',
      color: card.dataset.color,
      sections: [...card.querySelectorAll('.org-section')].map((section) => ({
        title: section.querySelector('h4').textContent,
        members: [...section.querySelectorAll('[data-member]')].map((member) => member.dataset.name),
      })),
      children: cardsOf(branch.querySelector(':scope > .org-children') ?? document.createElement('ul')),
    };
  });
}

// ── An SVG of its own, as `orgChartSvg`: the outline exports as the tree ──
const CARD_WIDTH = 248;
const GAP_SIBLING = 28;
const GAP_DEPTH = 44;
const MARGIN = 32;
const HEADER = 50;
const SUBTITLE = 18;
const SECTION_TITLE = 24;
const MEMBER_LINE = 19;
const SECTION_END = 6;
const INK = { background: '#ffffff', card: '#f8f8fa', border: '#d9d9e0', text: '#18181b', muted: '#5f5f6b', link: '#a1a1aa', accent: '#6366f1' };

// A control character from Discord would make the SVG unreadable.
// eslint-disable-next-line no-control-regex
const escaped = (text) => text.replace(/[\u0000-\u0008\u000B\u000C\u000E-\u001F]/g, '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const fit = (text, most) => {
  const chars = Array.from(text);
  return chars.length > most ? `${chars.slice(0, most - 1).join('')}…` : text;
};
const heightOf = (card) => HEADER + (card.subtitle ? SUBTITLE : 0)
  + card.sections.reduce((sum, section) => sum + SECTION_TITLE + Math.max(1, section.members.length) * MEMBER_LINE + SECTION_END, 0);
function measure(card, horizontal) {
  const children = card.children.map((child) => measure(child, horizontal));
  const height = heightOf(card);
  const span = children.reduce((sum, child) => sum + child.span, 0) + GAP_SIBLING * Math.max(0, children.length - 1);
  return { card, height, children, span: Math.max(horizontal ? height : CARD_WIDTH, span) };
}
function cardSvg(card, height, x, y, noMember) {
  // A color of the page, not one of its own, would be lost in the file.
  const color = escaped(/^#[\da-f]{3,8}$/i.test(card.color) ? card.color : INK.accent);
  const parts = [
    `<rect x="${x}" y="${y}" width="${CARD_WIDTH}" height="${height}" rx="10" fill="${INK.card}" stroke="${INK.border}"/>`,
    `<rect x="${x}" y="${y + 12}" width="3" height="24" rx="1.5" fill="${color}"/>`,
    `<text x="${x + 16}" y="${y + 30}" font-size="15" font-weight="600" fill="${INK.text}">${escaped(fit(card.title, 26))}</text>`,
  ];
  let line = y + HEADER;
  if (card.subtitle) {
    parts.push(`<text x="${x + 16}" y="${line - 4}" font-size="12" fill="${INK.muted}">${escaped(fit(card.subtitle, 36))}</text>`);
    line += SUBTITLE;
  }
  for (const section of card.sections) {
    parts.push(`<text x="${x + 16}" y="${line + 14}" font-size="12" font-weight="600" fill="${INK.muted}">${escaped(fit(section.title, 30))} (${section.members.length})</text>`);
    line += SECTION_TITLE;
    for (const member of section.members) {
      parts.push(`<text x="${x + 16}" y="${line + 12}" font-size="13" fill="${INK.text}">${escaped(fit(member, 32))}</text>`);
      line += MEMBER_LINE;
    }
    if (!section.members.length) {
      parts.push(`<text x="${x + 16}" y="${line + 12}" font-size="12" fill="${INK.muted}">${escaped(noMember)}</text>`);
      line += MEMBER_LINE;
    }
    line += SECTION_END;
  }
  return parts.join('');
}
function drawing(cards, layout, noMember) {
  const horizontal = layout === 'horizontal';
  const out = [];
  let right = 0;
  let bottom = 0;
  // `cross` runs between siblings, `depth` from a level to the next. Gives where the card is linked.
  const place = (box, cross, depth) => {
    const size = horizontal ? box.height : CARD_WIDTH;
    const center = cross + box.span / 2;
    const x = horizontal ? depth : center - size / 2;
    const y = horizontal ? center - size / 2 : depth;
    out.push(cardSvg(box.card, box.height, x, y, noMember));
    right = Math.max(right, x + CARD_WIDTH);
    bottom = Math.max(bottom, y + box.height);
    const fromX = horizontal ? x + CARD_WIDTH : center;
    const fromY = horizontal ? center : y + box.height;
    const next = (horizontal ? x + CARD_WIDTH : y + box.height) + GAP_DEPTH;
    const span = box.children.reduce((sum, child) => sum + child.span, 0) + GAP_SIBLING * Math.max(0, box.children.length - 1);
    let cursor = cross + (box.span - span) / 2;
    for (const child of box.children) {
      const to = place(child, cursor, next);
      const middle = next - GAP_DEPTH / 2;
      const path = horizontal ? `M${fromX} ${fromY}H${middle}V${to.y}H${to.x}` : `M${fromX} ${fromY}V${middle}H${to.x}V${to.y}`;
      out.push(`<path d="${path}" fill="none" stroke="${INK.link}"/>`);
      cursor += child.span + GAP_SIBLING;
    }
    return horizontal ? { x, y: center } : { x: center, y };
  };
  let cursor = MARGIN;
  for (const card of cards) {
    const box = measure(card, horizontal);
    place(box, cursor, MARGIN);
    cursor += box.span + GAP_SIBLING;
  }
  const width = Math.ceil(right + MARGIN);
  const height = Math.ceil(bottom + MARGIN);
  const source = `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" font-family="system-ui, -apple-system, 'Segoe UI', sans-serif"><rect width="${width}" height="${height}" fill="${INK.background}"/>${out.join('')}</svg>`;
  return { source, width, height };
}

const safeName = (name) => name.replace(/[^\p{L}\p{N} _-]+/gu, '').trim() || 'organigramme';
function save(blob, name) {
  const link = Object.assign(document.createElement('a'), { href: URL.createObjectURL(blob), download: name });
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
}
/** At twice the size to stay sharp once shared, smaller if a canvas couldn't hold it. */
async function savePng({ source, width, height }, file) {
  const image = new Image();
  await new Promise((resolve, reject) => {
    image.onload = resolve;
    image.onerror = reject;
    // In `data:`: the page's rules refuse `blob:`.
    image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(source)}`;
  });
  const scale = Math.min(2, 16000 / Math.max(width, height));
  const canvas = Object.assign(document.createElement('canvas'), { width: Math.ceil(width * scale), height: Math.ceil(height * scale) });
  const context = canvas.getContext('2d');
  context.scale(scale, scale);
  context.drawImage(image, 0, 0);
  const blob = await new Promise((resolve) => canvas.toBlob(resolve, 'image/png'));
  if (!blob) throw new Error('png');
  save(blob, `${safeName(file)}.png`);
}
