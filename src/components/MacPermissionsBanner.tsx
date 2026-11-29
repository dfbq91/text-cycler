import { ExternalLink, RefreshCw, ShieldAlert } from "lucide-react";

interface MacPermissionsBannerProps {
  visible: boolean;
  checking: boolean;
  onOpenSettings: () => void;
  onRecheck: () => void;
}

export function MacPermissionsBanner({
  visible,
  checking,
  onOpenSettings,
  onRecheck,
}: MacPermissionsBannerProps) {
  if (!visible) return null;

  return (
    <div
      role="alert"
      className="rounded-xl border border-amber-300/80 bg-amber-50/90 px-3 py-2.5 text-amber-950 dark:border-amber-500/30 dark:bg-amber-950/40 dark:text-amber-100"
    >
      <div className="flex items-start gap-2.5">
        <ShieldAlert className="mt-0.5 h-4 w-4 shrink-0 text-amber-600 dark:text-amber-400" />
        <div className="min-w-0 flex-1 space-y-1.5">
          <p className="text-[11.5px] leading-snug">
            <span className="font-semibold">Permiso de Accesibilidad requerido.</span>{" "}
            Activa Text Cycler en Ajustes del Sistema → Privacidad y seguridad →
            Accesibilidad para emitir ⌘C / ⌘V.
          </p>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={onOpenSettings}
              className="inline-flex items-center gap-1 rounded-md bg-amber-600 px-2.5 py-1 text-[11px] font-medium text-white shadow-xs transition hover:bg-amber-700 active:scale-[0.98] dark:bg-amber-500 dark:text-zinc-950 dark:hover:bg-amber-400"
            >
              <ExternalLink className="h-3 w-3" />
              Abrir Ajustes
            </button>
            <button
              type="button"
              onClick={onRecheck}
              disabled={checking}
              className="inline-flex items-center gap-1 rounded-md border border-amber-400/70 bg-white/70 px-2 py-1 text-[11px] font-medium text-amber-900 transition hover:bg-white disabled:opacity-50 dark:border-amber-500/30 dark:bg-amber-950/50 dark:text-amber-200 dark:hover:bg-amber-900/50"
            >
              <RefreshCw
                className={`h-3 w-3 ${checking ? "animate-spin" : ""}`}
              />
              Verificar
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
