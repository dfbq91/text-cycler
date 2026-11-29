# Text Cycler (Tauri v2 + Rust)

Aplicación de escritorio multiplataforma (macOS, Windows, Linux) construida sobre **Tauri v2 (Rust)** y **React 19 + TypeScript + Tailwind CSS**. Permite seleccionar texto en cualquier ventana del sistema operativo y presionar un atajo global para ciclar entre transformaciones configurables manteniendo siempre la reversibilidad exacta hacia el texto original (`N + 1`).

## Requisitos previos

- **Node.js** 20+ y **npm**
- **Rust** (stable, Edition 2021) y **Cargo**
- **macOS:** Xcode Command Line Tools y permiso de **Accesibilidad** en *Ajustes del Sistema → Privacidad y seguridad → Accesibilidad*
- **Windows:** WebView2 + Visual Studio C++ Build Tools
- **Linux:** dependencias de sistema de Tauri v2 (`webkit2gtk`, `libayatana-appindicator3-dev`, `libxdo-dev` / X11)

## Comandos principales

```bash
# Instalar dependencias del frontend
npm install

# Ejecutar en modo desarrollo (Tauri v2 + Vite HMR)
npm run tauri dev

# Compilar bundle de producción para tu sistema operativo
npm run tauri build

# Ejecutar tests unitarios del motor de transformaciones y ciclo (Rust)
cd src-tauri && cargo test

# Verificar TypeScript y bundle del frontend
npm run build
```

## Atajo global por defecto

- **macOS:** `⌘ Cmd + ⌥ Option + ⇧ Shift + T` (`Super+Alt+Shift+T`)
- **Windows / Linux:** `Ctrl + Alt + Shift + T` (`Ctrl+Alt+Shift+T`)

## Consideraciones por plataforma

- **macOS:** La app verifica `AXIsProcessTrusted()` al iniciar y muestra un banner directo para abrir *Ajustes del Sistema → Privacidad y seguridad → Accesibilidad* si falta el permiso.
- **Windows:** Usa esperas deterministas (`35 ms` post-Copy, `40 ms` pre-Paste) y liberación lógica de modificadores antes de inyectar `Ctrl+C` / `Ctrl+V`.
- **Linux:** Soporte completo en **X11** y **XWayland**. En compositores **Wayland** modernos, los atajos globales y la inyección de teclado están restringidos por el compositor; utiliza el portal `org.freedesktop.portal.GlobalShortcuts` cuando esté disponible en el entorno.
