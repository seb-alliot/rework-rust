// What the bot lays out, shown an element at a time while it works
// (`build_sequence.html`). It never gets ahead of the bot: until `finish` is called, the
// last element is kept back.
const CRUISE = 90;
/** Once the bot is done. */
const CATCH_UP = 22;
/** For the last one to be seen. */
const LINGER = 450;

/**
 * Starts showing `items`: `{ name, kind, isAdopted }`. `finish()`: the bot is done, it
 * resolves once all is shown. `stop()`: it failed.
 */
export function startSequence(box, items) {
  const part = (name) => box.querySelector(`[data-build-${name}]`);
  const list = part('list');
  let count = 0;
  let timer;
  /** Called once all is shown; set by `finish`. */
  let done = null;

  function row({ name, kind, isAdopted }) {
    const line = part('row').content.cloneNode(true);
    for (const icon of line.querySelectorAll('[data-build-kind]')) if (icon.dataset.buildKind !== kind) icon.remove();
    line.querySelector('[data-build-name]').textContent = name;
    line.querySelector(isAdopted ? '[data-build-made]' : '[data-build-adopted]').remove();
    return line;
  }

  function draw() {
    part('count').textContent = count;
    part('total').textContent = items.length;
    part('bar').style.width = `${items.length ? (count / items.length) * 100 : 0}%`;
    list.scrollTop = list.scrollHeight;
  }

  function show(isDone) {
    part('running').hidden = isDone;
    part('done').hidden = !isDone;
  }

  function end() {
    show(true);
    done();
  }

  function goOn() {
    clearTimeout(timer);
    if (count < items.length - (done ? 0 : 1)) {
      timer = setTimeout(() => {
        list.append(row(items[count]));
        count += 1;
        draw();
        goOn();
      }, done ? CATCH_UP : CRUISE);
    } else if (done) {
      timer = setTimeout(end, LINGER);
    }
  }

  list.replaceChildren();
  show(false);
  draw();
  goOn();
  return {
    finish: () => new Promise((resolve) => {
      done = resolve;
      goOn();
    }),
    stop: () => clearTimeout(timer),
  };
}
