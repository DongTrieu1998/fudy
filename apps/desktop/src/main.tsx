import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';

import { blockContextMenu } from './block-context-menu';
import { AboutWindow } from './features/about';
import './styles/base.css';

const root = document.getElementById('root');
if (!root) throw new Error('index.html has no #root');

blockContextMenu({ isDev: import.meta.env.DEV });

createRoot(root).render(
  <StrictMode>
    <AboutWindow />
  </StrictMode>,
);
