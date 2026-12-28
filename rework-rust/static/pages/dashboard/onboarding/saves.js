// The writes the member doesn't wait for: the next step opens at once, and what fails
// is told with a way to try again.
import { notices } from 'kotbo/notices';
import { play } from 'kotbo/onboarding-rewards';
import { setup, wizard } from 'kotbo/onboarding-wizard';

const TIME_TO_READ = 10_000;

const pending = new Set();
/** The last failure of each step: what tries it again. */
const failed = new Map();

// A form that leaves with its page may never say how it ended.
document.addEventListener('kotbo:leaves', () => {
  pending.clear();
  failed.clear();
});

/** A form sent in the background outlives its screen: htmx sends none that left the
 * page. */
export function keepForm(form) {
  document.querySelector('[data-onboarding]').append(form);
  return form;
}

/** Runs `task` and marks `step` as done once it has worked. */
export function saveInBackground(step, task, failure) {
  const again = () => saveInBackground(step, task, failure);
  const attempt = async () => {
    try {
      await task();
      wizard.markDone(step);
    } catch (error) {
      failed.set(step, again);
      play('error');
      notices.error(error.reason || failure, {
        time: TIME_TO_READ,
        link: {
          href: '#',
          textContent: setup.said.common_retry,
          onclick: (event) => {
            event.preventDefault();
            event.currentTarget.closest('.notice').querySelector('button').click();
            again();
          },
        },
      });
    }
  };
  failed.delete(step);
  const run = attempt().finally(() => pending.delete(run));
  pending.add(run);
  return run;
}

/** Waits for all of them, after a second try of those that failed; `false` when some
 * still do. */
export async function settleSaves() {
  await Promise.all(pending);
  await Promise.all([...failed.values()].map((again) => again()));
  return failed.size === 0;
}
