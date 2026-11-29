# Text Cycler (Tauri v2 + Rust)

Cross-platform desktop application (macOS, Windows, Linux) built on **Tauri v2 (Rust)** and **React 19 + TypeScript + Tailwind CSS**. It lets you select text in any OS window and press a global shortcut to cycle through configurable transformations while always preserving exact reversibility back to the original text (`N + 1`).

![Text Cycler Demo](assets/demo.gif)

## Prerequisites

- **Node.js** 20+ and **npm**
- **Rust** (stable, Edition 2021) and **Cargo**
- **macOS:** Xcode Command Line Tools and **Accessibility** permission in *System Settings → Privacy & Security → Accessibility*
- **Windows:** WebView2 + Visual Studio C++ Build Tools
- **Linux:** Tauri v2 system dependencies (`libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libxkbcommon-dev`, `patchelf`)

## Download & Install

Prebuilt installers are published on the [GitHub Releases](https://github.com/dfbq91/text-cycler/releases) page:

- **macOS (Apple Silicon M1–M4):** `*_aarch64.dmg`
- **macOS (Intel):** `*_x64.dmg`
- **Windows (x64):** `*_x64-setup.exe` (NSIS) or `*_x64_en-US.msi`
- **Linux (x64):** `*.AppImage`, `*.deb`, or `*.rpm`

> **Unsigned build notes:**
> - **macOS:** After dragging **Text Cycler.app** to `/Applications`, if Gatekeeper blocks it, run `xattr -cr "/Applications/Text Cycler.app"` and then enable Accessibility permission in *System Settings → Privacy & Security → Accessibility*.
> - **Windows:** If Defender SmartScreen warns on first launch, click **More info → Run anyway**.

## Creating a GitHub Release

The workflow in `.github/workflows/release.yml` automatically builds macOS (Apple Silicon + Intel), Windows (x64), and Linux (x64) installers and attaches them to a draft GitHub Release:

1. Bump the version consistently in `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json`.
2. Commit and push a matching tag:
   ```bash
   git tag v0.1.0
   git push origin v0.1.0
   ```
3. Wait for the **Release** workflow in GitHub Actions to finish, then review and publish the draft release.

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
