import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { App } from './App.tsx';
import { followTheme } from './lib/theme.ts';
import './index.css';

const root = document.getElementById('root');
if (!root) throw new Error('Missing #root element');

followTheme(document.documentElement);

createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
