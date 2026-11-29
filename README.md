# Text Cycler (Tauri v2 + Rust)

Cross-platform desktop application (macOS, Windows, Linux) built on **Tauri v2 (Rust)** and **React 19 + TypeScript + Tailwind CSS**. It lets you select text in any OS window and press a global shortcut to cycle through configurable transformations while always preserving exact reversibility back to the original text (`N + 1`).

![Text Cycler Demo](assets/demo.gif)

## Prerequisites

- **Node.js** 20+ and **npm**
- **Rust** (stable, Edition 2021) and **Cargo**
- **macOS:** Xcode Command Line Tools and **Accessibility** permission in *System Settings → Privacy & Security → Accessibility*
- **Windows:** WebView2 + Visual Studio C++ Build Tools
- **Linux:** Tauri v2 system dependencies (`webkit2gtk`, `libayatana-appindicator3-dev`, `libxdo-dev` / X11)

## Main commands

```bash
# Install frontend dependencies
npm install

# Run in development mode (Tauri v2 + Vite HMR)
npm run tauri dev

# Build production bundle for your operating system
npm run tauri build

# Run unit tests for the transformation and cycle engine (Rust)
cd src-tauri && cargo test

# Verify TypeScript and frontend bundle
npm run build
```

## Default global shortcut

- **macOS:** `⌘ Cmd + ⌥ Option + ⇧ Shift + T` (`Super+Alt+Shift+T`)
- **Windows / Linux:** `Ctrl + Alt + Shift + T` (`Ctrl+Alt+Shift+T`)

## Platform notes

- **macOS:** The app checks `AXIsProcessTrusted()` on startup and displays a direct banner to open *System Settings → Privacy & Security → Accessibility* if permission is missing.
- **Windows:** Uses deterministic delays (`35 ms` post-Copy, `40 ms` pre-Paste) and logical modifier release before injecting `Ctrl+C` / `Ctrl+V`.
- **Linux:** Full support on **X11** and **XWayland**. On modern **Wayland** compositors, global shortcuts and keyboard injection are restricted by the compositor; use the `org.freedesktop.portal.GlobalShortcuts` portal when available in your environment.
