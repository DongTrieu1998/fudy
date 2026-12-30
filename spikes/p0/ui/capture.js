const { invoke } = window.__TAURI__.core;
const input = document.querySelector('input');
const report = (command) => invoke(command).catch(console.error);

window.addEventListener('focus', () => {
  input.focus();
  report('capture_focused');
});
// Says only that something arrived, never what.
input.addEventListener('input', () => report('capture_input'));
// True between the press and the release of an Esc that closes the box.
let closing = false;
window.addEventListener('keydown', (event) => {
  // While composing, Esc belongs to the input method.
  if (event.key !== 'Escape' || event.isComposing) return;
  // WebKitGTK sends a key the page did not handle back to the window, and first
  // notes to let the next key press pass by. If the box is hidden by then, the
  // note stays and the first key of the next opening is lost.
  event.preventDefault();
  // A repeat alone comes from an Esc that was meant for something else, such as
  // the input method.
  if (!event.repeat) closing = true;
});
// Hidden on the release, so that the repeats of a held Esc do not reach the app
// below. Should the release get lost, the next Esc closes the box.
window.addEventListener('keyup', (event) => {
  if (event.key !== 'Escape' || !closing) return;
  closing = false;
  report('capture_hide');
});
window.addEventListener('blur', () => {
  closing = false;
});
window.addEventListener('contextmenu', (event) => event.preventDefault());
window.addEventListener('load', () => {
  input.focus();
  report('capture_loaded');
});
