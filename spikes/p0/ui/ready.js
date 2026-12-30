// Until the page has painted, any error means it may never do so. This file is
// loaded first, so it also hears a script that does not parse.
function reportFailure(error) {
  window.__TAURI__.core.invoke('ui_failed', { message: String(error) }).catch(console.error);
}
const onStartupError = (event) => reportFailure(event.message);
window.addEventListener('error', onStartupError);

// The webview's own menu offers "Reload", which loses the state of the page.
window.addEventListener('contextmenu', (event) => event.preventDefault());

// Two animation frames: the first one is scheduled before the page is painted,
// the second one runs after that paint.
function reportReady() {
  window.removeEventListener('error', onStartupError);
  requestAnimationFrame(() => {
    requestAnimationFrame(() => {
      window.__TAURI__.core.invoke('ui_ready').catch(console.error);
    });
  });
}
