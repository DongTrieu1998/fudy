import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';

import { App } from './app';
import { blockContextMenu } from './block-context-menu';
import '@fudy/paper/tokens.css';
import './styles/base.css';

const root = document.getElementById('root');
if (!root) throw new Error('index.html has no #root');

blockContextMenu({ isDev: import.meta.env.DEV });

createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
