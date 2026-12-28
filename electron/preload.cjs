// Preload bridge for ChordiNation Studio.
// Exposes a tiny, safe surface to the web app (the Rust/WASM UI detects
// `window.chordiStudio` and switches its wording to desktop mode).
// The renderer itself has no Node access (contextIsolation + sandbox on).

const { contextBridge } = require('electron');

contextBridge.exposeInMainWorld('chordiStudio', {
  isStudio: true,
  platform: process.platform,
  versions: {
    electron: process.versions.electron || '',
    chrome: process.versions.chrome || '',
    node: process.versions.node || '',
  },
});
