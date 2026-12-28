// `channel_picker.html`: a channel of the server, that the bot makes when none fits.
import { notices } from 'kotbo/notices';
import { filled } from 'kotbo/onboarding-screens';
import { sendForm } from 'kotbo/onboarding-server';
import { wizard } from 'kotbo/onboarding-wizard';

/** Runs the picker of `root`. What is picked is the answer `name` of the setup, empty
 * for none; until then it is the channel suggested. `redraw` is to call at each change. */
export function channelPicker(root, name) {
  const picker = root.querySelector('[data-channel-picker]');
  const { suggested, makesOnlyFirst } = picker.dataset;
  const said = JSON.parse(picker.dataset.said);
  const select = picker.querySelector('select');
  const button = picker.querySelector('[data-makes-channel]');
  let isMaking = false;

  const isOffered = (id) => [...select.options].some((option) => option.value === id);

  /** One removed from Discord since counts as none; without any channel, Discord didn't
   * answer, and nobody can tell. */
  function value() {
    const id = wizard.answers[name] ?? suggested;
    return select.options.length === 1 || isOffered(id) ? id : '';
  }

  function redraw() {
    const id = value();
    if (select.value !== id && isOffered(id)) {
      select.value = id;
      // For `search_select.js` alone: nobody picked it.
      select.dispatchEvent(new Event('change'));
    }
    button.hidden = Boolean(id && (wizard.answers[name] || makesOnlyFirst !== undefined));
    button.dataset.look = id ? 'quiet' : 'plain';
    button.setAttribute('aria-busy', String(isMaking));
    button.disabled = isMaking || document.querySelector('[data-onboarding]')?.dataset.busy !== undefined;
  }

  async function make() {
    if (isMaking) return;
    isMaking = true;
    redraw();
    try {
      const made = await sendForm(picker.querySelector('.onboarding-picker__form'));
      select.replaceChildren(select.options[0], ...made.channels.map((channel) => new Option(channel.name, channel.id)));
      wizard.answer({ [name]: made.id });
      notices.success(filled(made.created ? said.onb_channel_created : said.onb_channel_reused, { name: made.name }));
    } catch (error) {
      console.warn(error);
      notices.error(error.reason || said.onb_channel_create_failed);
    } finally {
      isMaking = false;
      redraw();
    }
  }

  button.addEventListener('click', make);
  picker.addEventListener('change', () => wizard.answer({ [name]: select.value }));

  return {
    redraw,
    get value() { return value(); },
    /** Its name without the `#`, empty for none. */
    get channel() {
      const id = value();
      return id && isOffered(id) ? [...select.options].find((option) => option.value === id).text.replace(/^#/, '') : '';
    },
  };
}
