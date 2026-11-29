import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { RefreshCw, SlidersHorizontal } from "lucide-react";
import { MacPermissionsBanner } from "./components/MacPermissionsBanner";
import { ShortcutRecorder } from "./components/ShortcutRecorder";
import { TransformList } from "./components/TransformList";
import {
  AppConfig,
  DEFAULT_CONFIG,
  PREVIEW_SAMPLE,
  PlatformInfo,
  TransformId,
  TransformItemConfig,
  computeLocalPreviews,
  getConfig,
  getPlatformInfo,
  isTauriEnv,
  openAccessibilitySettings,
  previewTransforms,
  resetDefaultShortcut,
  saveConfig,
  updateShortcut,
} from "./types/config";

interface ToggleRowProps {
  id: string;
  label: string;
  description: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}

function ToggleRow({
  id,
  label,
  description,
  checked,
  onChange,
}: ToggleRowProps) {
  return (
    <div className="flex items-center justify-between gap-3 py-1.5">
      <label htmlFor={id} className="min-w-0 flex-1 cursor-pointer select-none">
        <div className="text-[12px] font-medium leading-tight text-zinc-800 dark:text-zinc-200">
          {label}
        </div>
        <div className="mt-0.5 text-[10.5px] leading-tight text-zinc-500 dark:text-zinc-400">
          {description}
        </div>
      </label>
      <button
        id={id}
        type="button"
        role="switch"
        aria-checked={checked}
        onClick={() => onChange(!checked)}
        className={`relative inline-flex h-5 w-9 shrink-0 cursor-pointer items-center rounded-full transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-indigo-500 ${
          checked
            ? "bg-indigo-600 dark:bg-indigo-500"
            : "bg-zinc-300 dark:bg-zinc-700"
        }`}
      >
        <span
          className={`inline-block h-3.5 w-3.5 transform rounded-full bg-white shadow-xs transition-transform ${
            checked ? "translate-x-[18px]" : "translate-x-[3px]"
          }`}
        />
      </button>
    </div>
  );
}

export default function App() {
  const [config, setConfig] = useState<AppConfig>(DEFAULT_CONFIG);
  const [platform, setPlatform] = useState<PlatformInfo>({
    os: "macos",
    default_shortcut: DEFAULT_CONFIG.shortcut,
    accessibility_trusted: true,
  });
  const [previews, setPreviews] = useState<Record<TransformId, string>>(() =>
    computeLocalPreviews(PREVIEW_SAMPLE, true)
  );
  const [checkingPerms, setCheckingPerms] = useState(false);
  const [globalError, setGlobalError] = useState<string | null>(null);

  const refreshPlatformInfo = useCallback(async () => {
    setCheckingPerms(true);
    try {
      const info = await getPlatformInfo();
      setPlatform(info);
    } finally {
      setCheckingPerms(false);
    }
  }, []);

  // Initial load of persisted config and OS capabilities.
  useEffect(() => {
    let active = true;
    (async () => {
      try {
        const [loadedConfig, info] = await Promise.all([
          getConfig(),
          getPlatformInfo(),
        ]);
        if (!active) return;
        setConfig(loadedConfig);
        setPlatform(info);
      } catch (err) {
        if (active) {
          setGlobalError(
            typeof err === "string"
              ? err
              : "No se pudo cargar la configuración."
          );
        }
      }
    })();
    return () => {
      active = false;
    };
  }, []);

  // Recompute live transform examples from Rust backend whenever normalization toggles.
  useEffect(() => {
    let active = true;
    setPreviews(
      computeLocalPreviews(PREVIEW_SAMPLE, config.normalize_special_chars)
    );
    previewTransforms(PREVIEW_SAMPLE, config.normalize_special_chars)
      .then((res) => {
        if (active) setPreviews(res);
      })
      .catch(() => {
        // Local fallback already populated.
      });
    return () => {
      active = false;
    };
  }, [config.normalize_special_chars]);

  // Keep UI synchronized with System Tray events and macOS accessibility checks.
  useEffect(() => {
    const onFocus = () => {
      void refreshPlatformInfo();
    };
    window.addEventListener("focus", onFocus);

    if (!isTauriEnv()) {
      return () => window.removeEventListener("focus", onFocus);
    }

    let unlistenConfig: (() => void) | undefined;
    let unlistenAccess: (() => void) | undefined;

    listen<AppConfig>("config-updated", (event) => {
      setConfig(event.payload);
    }).then((fn) => {
      unlistenConfig = fn;
    });

    listen("accessibility-required", () => {
      void refreshPlatformInfo();
    }).then((fn) => {
      unlistenAccess = fn;
    });

    return () => {
      window.removeEventListener("focus", onFocus);
      unlistenConfig?.();
      unlistenAccess?.();
    };
  }, [refreshPlatformInfo]);

  const persistUpdate = useCallback(
    async (patch: Partial<AppConfig>) => {
      setGlobalError(null);
      const previous = config;
      const optimistic: AppConfig = { ...config, ...patch };
      setConfig(optimistic);
      try {
        const saved = await saveConfig(optimistic);
        setConfig(saved);
      } catch (err) {
        setConfig(previous);
        setGlobalError(
          typeof err === "string"
            ? err
            : err instanceof Error
              ? err.message
              : "Error al guardar la configuración."
        );
      }
    },
    [config]
  );

  const handleCommitShortcut = useCallback(async (newShortcut: string) => {
    setGlobalError(null);
    const updated = await updateShortcut(newShortcut);
    setConfig(updated);
  }, []);

  const handleResetShortcut = useCallback(async () => {
    setGlobalError(null);
    const updated = await resetDefaultShortcut();
    setConfig(updated);
  }, []);

  const handleTransformsChange = useCallback(
    (transforms: TransformItemConfig[]) => {
      void persistUpdate({ transforms });
    },
    [persistUpdate]
  );

  return (
    <div className="flex h-full flex-col bg-white text-zinc-900 dark:bg-zinc-950 dark:text-zinc-100">
      {/* Compact native-style Header + Master Switch */}
      <header className="flex shrink-0 items-center justify-between border-b border-zinc-200/80 px-4 py-3 dark:border-zinc-800/90">
        <div className="flex items-center gap-2.5">
          <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-gradient-to-br from-indigo-600 to-violet-600 text-white shadow-xs">
            <RefreshCw className="h-4 w-4" />
          </div>
          <div>
            <h1 className="text-[14px] font-semibold leading-tight tracking-tight">
              Text Cycler
            </h1>
            <div className="mt-0.5 flex items-center gap-1.5">
              <span
                className={`h-1.5 w-1.5 rounded-full ${
                  config.enabled
                    ? "bg-emerald-500"
                    : "bg-zinc-400 dark:bg-zinc-600"
                }`}
              />
              <span className="text-[11px] font-medium text-zinc-500 dark:text-zinc-400">
                {config.enabled ? "Activo en segundo plano" : "Pausado"}
              </span>
            </div>
          </div>
        </div>

        <div className="flex items-center gap-2">
          <span
            className={`text-[11px] font-semibold ${
              config.enabled
                ? "text-emerald-600 dark:text-emerald-400"
                : "text-zinc-500 dark:text-zinc-400"
            }`}
          >
            {config.enabled ? "Activo" : "Pausado"}
          </span>
          <button
            type="button"
            role="switch"
            aria-checked={config.enabled}
            aria-label="Activar o pausar Text Cycler"
            onClick={() => void persistUpdate({ enabled: !config.enabled })}
            className={`relative inline-flex h-6 w-11 shrink-0 cursor-pointer items-center rounded-full transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-indigo-500 ${
              config.enabled
                ? "bg-emerald-500 dark:bg-emerald-500"
                : "bg-zinc-300 dark:bg-zinc-700"
            }`}
          >
            <span
              className={`inline-block h-4.5 w-4.5 transform rounded-full bg-white shadow-xs transition-transform ${
                config.enabled ? "translate-x-[23px]" : "translate-x-[3px]"
              }`}
            />
          </button>
        </div>
      </header>

      {/* Scrollable Main Content */}
      <main className="flex-1 space-y-3 overflow-y-auto px-4 py-3">
        <MacPermissionsBanner
          visible={platform.os === "macos" && !platform.accessibility_trusted}
          checking={checkingPerms}
          onOpenSettings={() => void openAccessibilitySettings()}
          onRecheck={() => void refreshPlatformInfo()}
        />

        {globalError && (
          <div
            role="alert"
            className="rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-[11.5px] text-red-700 dark:border-red-500/30 dark:bg-red-950/50 dark:text-red-300"
          >
            {globalError}
          </div>
        )}

        <ShortcutRecorder
          shortcut={config.shortcut}
          defaultShortcut={platform.default_shortcut}
          os={platform.os}
          onCommitShortcut={handleCommitShortcut}
          onResetDefault={handleResetShortcut}
        />

        <TransformList
          items={config.transforms}
          previews={previews}
          onChange={handleTransformsChange}
        />

        {/* General Options */}
        <section className="rounded-xl border border-zinc-200/80 bg-zinc-50/70 px-3 py-2.5 dark:border-zinc-800 dark:bg-zinc-900/60">
          <div className="mb-1 flex items-center gap-1.5">
            <SlidersHorizontal className="h-3.5 w-3.5 text-indigo-600 dark:text-indigo-400" />
            <h2 className="text-[12px] font-semibold tracking-tight text-zinc-800 dark:text-zinc-200">
              Opciones generales
            </h2>
          </div>

          <div className="divide-y divide-zinc-200/70 dark:divide-zinc-800/80">
            <ToggleRow
              id="opt-normalize"
              label="Normalizar acentos y caracteres especiales"
              description="á → a, ñ → n, ü → u y elimina puntuación residual"
              checked={config.normalize_special_chars}
              onChange={(checked) =>
                void persistUpdate({ normalize_special_chars: checked })
              }
            />
            <ToggleRow
              id="opt-autostart"
              label="Iniciar automáticamente con el sistema"
              description="Ejecuta Text Cycler al iniciar sesión"
              checked={config.autostart}
              onChange={(checked) =>
                void persistUpdate({ autostart: checked })
              }
            />
            <ToggleRow
              id="opt-restore-clipboard"
              label="Restaurar portapapeles después de transformar"
              description="Conserva tu contenido previo tras 150 ms"
              checked={config.restore_clipboard}
              onChange={(checked) =>
                void persistUpdate({ restore_clipboard: checked })
              }
            />
          </div>
        </section>
      </main>
    </div>
  );
}
