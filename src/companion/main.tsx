import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { CompanionApp } from './CompanionApp';
import '../character/character.css';
import '../shared/theme.css';
import './companion.css';

const root = document.getElementById('root');
if (root) {
  createRoot(root).render(
    <StrictMode>
      <CompanionApp />
    </StrictMode>,
  );
}
