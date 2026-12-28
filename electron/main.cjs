// ChordiNation Studio — Electron desktop shell for the Rust/WASM app.
//
// The web app is built by Trunk into ../dist. In production this main process
// serves those files over a privileged `app://` protocol (secure context, so
// Web MIDI / WebAudio work exactly as on HTTPS), and when packaged the dist
// folder is shipped as an extra resource next to the executable.

const { app, BrowserWindow, Menu, protocol, shell, dialog, net } = require('electron');
const path = require('node:path');
const fs = require('node:fs');
const { pathToFileURL } = require('node:url');

const DEV_URL = process.env.CHORDI_DEV_URL || 'http://localhost:8080';
const isDev = process.argv.includes('--dev') || !!process.env.CHORDI_DEV_URL;

const DIST_DIR = app.isPackaged
  ? path.join(process.resourcesPath, 'dist')
  : path.join(__dirname, '..', 'dist');

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.wasm': 'application/wasm',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.svg': 'image/svg+xml',
  '.ico': 'image/x-icon',
  '.woff': 'font/woff',
  '.woff2': 'font/woff2',
};

// Must be called before the app is ready.
protocol.registerSchemesAsPrivileged([
  { scheme: 'app', privileges: { standard: true, secure: true, supportFetchAPI: true, stream: true } },
]);

function serveAppFile(request) {
  return (async () => {
    const url = new URL(request.url);
    let pathname = decodeURIComponent(url.pathname || '/');
    if (pathname === '/' || pathname === '') pathname = '/index.html';

    let filePath = path.normalize(path.join(DIST_DIR, pathname));
    // Prevent path traversal outside the dist folder.
    if (!filePath.startsWith(path.normalize(DIST_DIR))) {
      filePath = path.join(DIST_DIR, 'index.html');
    }
    if (!fs.existsSync(filePath) || fs.statSync(filePath).isDirectory()) {
      filePath = path.join(DIST_DIR, 'index.html');
    }
    try {
      const data = await fs.promises.readFile(filePath);
      const type = MIME[path.extname(filePath).toLowerCase()] || 'application/octet-stream';
      return new Response(data, { headers: { 'content-type': type } });
    } catch {
      return new Response('Not found', { status: 404 });
    }
  })();
}

let mainWindow = null;

function createWindow() {
  mainWindow = new BrowserWindow({
    width: 1440,
    height: 900,
    minWidth: 920,
    minHeight: 600,
    title: 'ChordiNation Studio',
    backgroundColor: '#14110d',
    autoHideMenuBar: false,
    icon: path.join(__dirname, 'icon.png'),
    webPreferences: {
      preload: path.join(__dirname, 'preload.cjs'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
      spellcheck: false,
    },
  });

  // Allow Web MIDI (and other harmless permissions the app uses) without prompts.
  mainWindow.webContents.session.setPermissionCheckHandler((_wc, permission) =>
    ['midi', 'media', 'audio-capture'].includes(permission),
  );
  mainWindow.webContents.session.setPermissionRequestHandler((_wc, permission, callback) =>
    callback(['midi', 'media', 'audio-capture'].includes(permission)),
  );

  mainWindow.webContents.setWindowOpenHandler(({ url }) => {
    if (/^https?:\/\//i.test(url)) shell.openExternal(url);
    return { action: 'deny' };
  });

  if (isDev) {
    mainWindow.loadURL(DEV_URL);
  } else if (fs.existsSync(path.join(DIST_DIR, 'index.html'))) {
    mainWindow.loadURL('app://chordin-ation/index.html');
  } else {
    mainWindow.loadURL(
      'data:text/html;charset=utf-8,' +
        encodeURIComponent(
          '<body style="font-family:sans-serif;background:#14110d;color:#f3e9d2;padding:32px">' +
            '<h1>ChordiNation Studio</h1>' +
            '<p>The web app has not been built yet. In the project folder, run:</p>' +
            '<pre style="background:#221d16;padding:16px;border-radius:8px">cargo install trunk\nnpm run build:web</pre>' +
            '<p>Then restart the app.</p></body>',
        ),
    );
  }

  mainWindow.on('closed', () => {
    mainWindow = null;
  });
}

function buildMenu() {
  const runningOnMac = process.platform === 'darwin';
  const template = [
    ...(runningOnMac ? [{ role: 'appMenu' }] : []),
    {
      label: 'File',
      submenu: [
        {
          label: 'Print Songbook\u2026',
          accelerator: 'CmdOrCtrl+P',
          click: () => mainWindow && mainWindow.webContents.print(),
        },
        { type: 'separator' },
        runningOnMac ? { role: 'close' } : { role: 'quit' },
      ],
    },
    {
      label: 'View',
      submenu: [
        { role: 'reload' },
        { role: 'forceReload' },
        { type: 'separator' },
        { role: 'resetZoom' },
        { role: 'zoomIn' },
        { role: 'zoomOut' },
        { type: 'separator' },
        { role: 'toggleDevTools' },
        { role: 'togglefullscreen' },
      ],
    },
    {
      label: 'Help',
      submenu: [
        {
          label: 'About ChordiNation Studio',
          click: () =>
            dialog.showMessageBox(mainWindow, {
              type: 'info',
              title: 'About ChordiNation Studio',
              message: 'ChordiNation Studio',
              detail:
                'Songbooks, notation, lyrics & chords, tablature and chord diagrams ' +
                'for guitar, ukulele, mandolin, 5-string banjo, bass and violin.\n\n' +
                `Electron ${process.versions.electron} \u00b7 Chromium ${process.versions.chrome}`,
            }),
        },
      ],
    },
  ];
  Menu.setApplicationMenu(Menu.buildFromTemplate(template));
}

// Only allow one running instance.
if (!app.requestSingleInstanceLock()) {
  app.quit();
} else {
  app.on('second-instance', () => {
    if (mainWindow) {
      if (mainWindow.isMinimized()) mainWindow.restore();
      mainWindow.focus();
    }
  });

  app.whenReady().then(() => {
    protocol.handle('app', serveAppFile);
    buildMenu();
    createWindow();

    app.on('activate', () => {
      if (BrowserWindow.getAllWindows().length === 0) createWindow();
    });
  });

  app.on('window-all-closed', () => {
    if (process.platform !== 'darwin') app.quit();
  });
}

// Keep net import referenced for potential future streaming use; silence linters.
void net;
