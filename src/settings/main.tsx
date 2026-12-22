import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { hideBrowserMenu } from '../shared/browserMenu';
import '../shared/theme.css';
import { SettingsApp } from './SettingsApp';
import './settings.css';

hideBrowserMenu();

const root = document.getElementById('root');
if (root) {
  createRoot(root).render(
    <StrictMode>
      <SettingsApp />
    </StrictMode>,
  );
}
