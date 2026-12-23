// The portal between two parts of a Wrapped: what was clicked grows over the
// screen, the change is made under it, then it rises like a curtain.
import { stick } from 'kotbo/wrapped-art';
import { copyOf, isCalm } from 'kotbo/wrapped-texts';

const COVERS_IN = 480;
const STAYS = 900;
const LEAVES_IN = 900;
const wait = (delay) => new Promise((resolve) => { setTimeout(resolve, delay); });
let isOpen = false;

/**
 * Runs `during` under the portal, which grows from the element `from`, or is there
 * at once with `null`. What `during` gives back, if it is a function, is called when
 * the portal rises: what it shows is seen coming in. Its error goes on, the portal
 * closed. `isUnderWay`: the page before was left under it, its entrance is over.
 */
export async function throughPortal(from, during, { tone = 'holo', title = '', isUnderWay = false } = {}) {
  const show = (made) => { if (typeof made === 'function') made(); };
  if (isCalm() || isOpen) {
    show(await during());
    return;
  }
  isOpen = true;
  const portal = copyOf('portal');
  portal.classList.add(`t-${tone}`);
  portal.classList.toggle('under-way', isUnderWay);
  if (from) {
    const box = from.getBoundingClientRect();
    portal.querySelector('.sheet').classList.add('grow');
    for (const [name, value] of Object.entries({
      '--t': `${box.top}px`,
      '--l': `${box.left}px`,
      '--r': `calc(100% - ${box.right}px)`,
      '--b': `calc(100% - ${box.bottom}px)`,
    })) portal.style.setProperty(name, value);
  }
  stick(portal.querySelector('.wr-sticker'), 260);
  portal.querySelector('p').textContent = title;
  portal.querySelector('p').hidden = !title;
  document.body.append(portal);
  let made;
  try {
    if (from) await wait(COVERS_IN);
    [made] = await Promise.all([during(), wait(STAYS)]);
  } finally {
    portal.classList.add('leaving');
    show(made);
    await wait(LEAVES_IN);
    portal.remove();
    isOpen = false;
  }
}
