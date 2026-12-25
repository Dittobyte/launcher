// Dittobyte launcher entry point (Marquee interface).
import '@fontsource-variable/instrument-sans/wdth.css';
import './style/tokens.css';
import './style/controls.css';
import './style/shell.css';
import './style/find-activity.css';
import './style/library.css';
import './style/overview.css';

// Dev in a plain browser only: load the mock before starting the shell so Vite strips it from production.
if (import.meta.env.DEV && !window.__TAURI_INTERNALS__) {
  await import('./dev/mock.js');
}

const { startShell } = await import('./shell/index.js');
startShell().catch((e) => console.error(e));
