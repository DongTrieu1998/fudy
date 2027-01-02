import { useLayoutEffect } from 'react';

import { windowLabel } from './api/window';
import { AboutWindow } from './features/about';
import { NoteLayer } from './features/layer';

/** Every window loads the same page. Its label says what to show. */
export function App() {
  const isLayer = windowLabel().startsWith('layer-');

  // Before the first paint. A layer covers the whole screen, so the page has no background
  // until it is known not to be one.
  useLayoutEffect(() => {
    document.documentElement.classList.add(isLayer ? 'layer-window' : 'app-window');
  }, [isLayer]);

  return isLayer ? <NoteLayer /> : <AboutWindow />;
}
