// `/t/{token}` (`pages/shared_transcript.html`): the page follows the theme.
import { isLight, showWhereWeAre } from 'kotbo/transcript-look';

document.querySelector('.transcript-page').classList.toggle('transcript-page--light', isLight);
const scope = document.querySelector('.discord-scope');
if (scope) showWhereWeAre(scope);
