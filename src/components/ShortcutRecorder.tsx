import { useCallback, useEffect, useState } from "react";
import { AlertCircle, CheckCircle2, Keyboard, RotateCcw } from "lucide-react";
import {
  formatShortcutTokens,
  resumeShortcut,
  suspendShortcut,
} from "../types/config";

interface ShortcutRecorderProps {
  shortcut: string;
  defaultShortcut: string;
  os: string;
  onCommitShortcut: (newShortcut: string) => Promise<void>;
  onResetDefault: () => Promise<void>;
}

const MODIFIER_CODES = new Set([
  "ShiftLeft",
  "ShiftRight",
  "ControlLeft",
  "ControlRight",
  "AltLeft",
  "AltRight",
  "MetaLeft",
  "MetaRight",
]);

/** Maps `KeyboardEvent.code` to a canonical Tauri shortcut primary key token. */
function mapPrimaryKeyFromCode(code: string): string | null {
  if (/^Key[A-Z]$/.test(code)) {
    return code.slice(3);
  }
  if (/^Digit[0-9]$/.test(code)) {
    return code.slice(5);
  }
  if (/^F([1-9]|1[0-2])$/.test(code)) {
    return code;
  }
  return null;
}

/** Client-side structural validation matching Section 4.2 before calling the OS backend. */
function validateCandidate(
  mods: string[],
  primaryKey: string
): string | null {
  if (mods.length === 0) {
    return "Incluye al menos un modificador (Ctrl/Cmd, Alt/Option o Shift) más una tecla principal.";
  }

  const isFunctionKey = /^F([1-9]|1[0-2])$/.test(primaryKey);
  if (mods.length === 1 && mods[0] === "Shift" && !isFunctionKey) {
    return "Agrega Ctrl/Cmd o Alt/Option junto con Shift para no interferir al escribir.";
  }

  const combo = [...mods, primaryKey].join("+").toUpperCase();
  const reserved = new Set([
    "SUPER+Q",
    "SUPER+W",
    "SUPER+H",
    "SUPER+M",
    "SUPER+C",
    "SUPER+V",
    "SUPER+X",
    "SUPER+Z",
    "CTRL+C",
    "CTRL+V",
    "CTRL+X",
    "CTRL+Z",
    "ALT+F4",
  ]);
  if (reserved.has(combo)) {
    return "Esta combinación está reservada por el sistema operativo o entra en conflicto con Copiar/Pegar.";
  }

  return null;
}

export function ShortcutRecorder({
  shortcut,
  defaultShortcut,
  os,
  onCommitShortcut,
  onResetDefault,
}: ShortcutRecorderProps) {
  const [recording, setRecording] = useState(false);
  const [liveMods, setLiveMods] = useState<string[]>([]);
  const [saving, setSaving] = useState(false);
  const [feedback, setFeedback] = useState<{
    kind: "error" | "success";
    message: string;
  } | null>(null);

  const stopRecording = useCallback(async (shouldResume: boolean) => {
    setRecording(false);
    setLiveMods([]);
    if (shouldResume) {
      try {
        await resumeShortcut();
      } catch {
        // Ignore resume failure if shortcut was paused.
      }
    }
  }, []);

  const startRecording = useCallback(async () => {
    setFeedback(null);
    setLiveMods([]);
    setRecording(true);
    try {
      await suspendShortcut();
    } catch {
      // Proceed even if already unregistered.
    }
  }, []);

  useEffect(() => {
    if (!recording) return;

    const collectModifiers = (e: KeyboardEvent): string[] => {
      const mods: string[] = [];
      if (e.metaKey) mods.push("Super");
      if (e.ctrlKey) mods.push("Ctrl");
      if (e.altKey) mods.push("Alt");
      if (e.shiftKey) mods.push("Shift");
      return mods;
    };

    const onKeyDown = async (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();

      if (e.key === "Escape") {
        await stopRecording(true);
        return;
      }

      const mods = collectModifiers(e);
      if (MODIFIER_CODES.has(e.code)) {
        setLiveMods(mods);
        return;
      }

      const primaryKey = mapPrimaryKeyFromCode(e.code);
      if (!primaryKey) {
        setFeedback({
          kind: "error",
          message:
            "Usa una letra, número o tecla de función (F1–F12) como tecla principal.",
        });
        await stopRecording(true);
        return;
      }

      const validationError = validateCandidate(mods, primaryKey);
      if (validationError) {
        setFeedback({ kind: "error", message: validationError });
        await stopRecording(true);
        return;
      }

      const candidate = [...mods, primaryKey].join("+");
      setRecording(false);
      setLiveMods([]);
      setSaving(true);
      try {
        await onCommitShortcut(candidate);
        setFeedback({
          kind: "success",
          message: "Atajo global registrado y guardado.",
        });
      } catch (err) {
        setFeedback({
          kind: "error",
          message:
            typeof err === "string"
              ? err
              : err instanceof Error
                ? err.message
                : "No se pudo registrar el atajo.",
        });
      } finally {
        setSaving(false);
      }
    };

    const onKeyUp = (e: KeyboardEvent) => {
      setLiveMods(collectModifiers(e));
    };

    const onBlur = () => {
      void stopRecording(true);
    };

    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("keyup", onKeyUp, true);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("keyup", onKeyUp, true);
      window.removeEventListener("blur", onBlur);
    };
  }, [recording, onCommitShortcut, stopRecording]);

  // Auto-clear success toast after 3.5 seconds while keeping errors visible.
  useEffect(() => {
    if (feedback?.kind !== "success") return;
    const timer = window.setTimeout(() => setFeedback(null), 3500);
    return () => window.clearTimeout(timer);
  }, [feedback]);

  const handleReset = async () => {
    if (recording) {
      await stopRecording(false);
    }
    setFeedback(null);
    setSaving(true);
    try {
      await onResetDefault();
      setFeedback({
        kind: "success",
        message: "Atajo restaurado al valor por defecto.",
      });
    } catch (err) {
      setFeedback({
        kind: "error",
        message:
          typeof err === "string"
            ? err
            : "No se pudo restaurar el atajo por defecto.",
      });
    } finally {
      setSaving(false);
    }
  };

  const displayTokens = formatShortcutTokens(shortcut, os);
  const liveTokens =
    liveMods.length > 0 ? formatShortcutTokens(liveMods.join("+"), os) : [];
  const isDefault =
    shortcut.toUpperCase() === defaultShortcut.toUpperCase();

  return (
    <section className="rounded-xl border border-zinc-200/80 bg-zinc-50/70 p-3 dark:border-zinc-800 dark:bg-zinc-900/60">
      <div className="mb-2 flex items-center justify-between">
        <div className="flex items-center gap-1.5">
          <Keyboard className="h-3.5 w-3.5 text-indigo-600 dark:text-indigo-400" />
          <h2 className="text-[12px] font-semibold tracking-tight text-zinc-800 dark:text-zinc-200">
            Atajo de teclado global
          </h2>
        </div>
        <div className="flex items-center gap-1.5">
          <button
            type="button"
            disabled={saving}
            onClick={() => (recording ? stopRecording(true) : startRecording())}
            className={`rounded-md px-2 py-1 text-[11px] font-medium transition active:scale-[0.98] disabled:opacity-50 ${
              recording
                ? "bg-zinc-200 text-zinc-800 hover:bg-zinc-300 dark:bg-zinc-800 dark:text-zinc-200 dark:hover:bg-zinc-700"
                : "bg-indigo-600 text-white hover:bg-indigo-700 dark:bg-indigo-500 dark:hover:bg-indigo-400"
            }`}
          >
            {recording ? "Cancelar" : "Cambiar atajo"}
          </button>
          <button
            type="button"
            disabled={saving || isDefault}
            onClick={handleReset}
            title="Restaurar por defecto"
            className="inline-flex items-center gap-1 rounded-md border border-zinc-200 bg-white px-2 py-1 text-[11px] font-medium text-zinc-600 transition hover:bg-zinc-100 hover:text-zinc-900 disabled:cursor-not-allowed disabled:opacity-40 dark:border-zinc-700 dark:bg-zinc-800/80 dark:text-zinc-300 dark:hover:bg-zinc-800 dark:hover:text-zinc-100"
          >
            <RotateCcw className="h-3 w-3" />
            Por defecto
          </button>
        </div>
      </div>

      <button
        type="button"
        disabled={saving}
        onClick={() => (recording ? stopRecording(true) : startRecording())}
        aria-label="Atajo de teclado"
        className={`flex w-full items-center justify-center gap-1.5 rounded-lg border px-3 py-2 text-center transition ${
          recording
            ? "border-indigo-500 bg-indigo-50/70 ring-2 ring-indigo-500/25 dark:border-indigo-400 dark:bg-indigo-950/40 dark:ring-indigo-400/20"
            : "border-zinc-200/90 bg-white hover:border-zinc-300 dark:border-zinc-800 dark:bg-zinc-950/70 dark:hover:border-zinc-700"
        }`}
      >
        {recording ? (
          liveTokens.length > 0 ? (
            <div className="flex flex-wrap items-center justify-center gap-1">
              {liveTokens.map((tok, i) => (
                <span key={`${tok}-${i}`} className="inline-flex items-center gap-1">
                  <kbd className="rounded-md border border-indigo-300 bg-white px-2 py-0.5 font-mono text-[11.5px] font-semibold text-indigo-700 shadow-2xs dark:border-indigo-500/40 dark:bg-indigo-950 dark:text-indigo-200">
                    {tok}
                  </kbd>
                  <span className="text-[11px] text-indigo-400">+</span>
                </span>
              ))}
              <span className="animate-pulse text-[11.5px] font-medium text-indigo-600 dark:text-indigo-300">
                tecla...
              </span>
            </div>
          ) : (
            <span className="animate-pulse text-[11.5px] font-medium text-indigo-600 dark:text-indigo-300">
              Grabando... presiona tu combinación (Esc para cancelar)
            </span>
          )
        ) : (
          <div className="flex flex-wrap items-center justify-center gap-1">
            {displayTokens.map((tok, idx) => (
              <span key={`${tok}-${idx}`} className="inline-flex items-center gap-1">
                {idx > 0 && (
                  <span className="text-[11px] font-medium text-zinc-400 dark:text-zinc-500">
                    +
                  </span>
                )}
                <kbd className="rounded-md border border-zinc-200 bg-zinc-100/90 px-2 py-0.5 font-mono text-[11.5px] font-semibold text-zinc-800 shadow-2xs dark:border-zinc-700 dark:bg-zinc-800 dark:text-zinc-100">
                  {tok}
                </kbd>
              </span>
            ))}
          </div>
        )}
      </button>

      {feedback && (
        <div
          role={feedback.kind === "error" ? "alert" : "status"}
          className={`mt-2 flex items-start gap-1.5 rounded-lg px-2.5 py-1.5 text-[11px] leading-snug ${
            feedback.kind === "error"
              ? "bg-red-50 text-red-700 dark:bg-red-950/50 dark:text-red-300"
              : "bg-emerald-50 text-emerald-700 dark:bg-emerald-950/50 dark:text-emerald-300"
          }`}
        >
          {feedback.kind === "error" ? (
            <AlertCircle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
          ) : (
            <CheckCircle2 className="mt-0.5 h-3.5 w-3.5 shrink-0" />
          )}
          <span>{feedback.message}</span>
        </div>
      )}
    </section>
  );
}
