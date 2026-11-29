import {
  DndContext,
  DragEndEvent,
  KeyboardSensor,
  PointerSensor,
  closestCenter,
  useSensor,
  useSensors,
} from "@dnd-kit/core";
import {
  SortableContext,
  arrayMove,
  sortableKeyboardCoordinates,
  useSortable,
  verticalListSortingStrategy,
} from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import { AlertTriangle, Check, GripVertical, ListOrdered } from "lucide-react";
import {
  PREVIEW_SAMPLE,
  TRANSFORM_META,
  TransformId,
  TransformItemConfig,
} from "../types/config";

interface TransformListProps {
  items: TransformItemConfig[];
  previews: Record<TransformId, string>;
  onChange: (next: TransformItemConfig[]) => void;
}

interface SortableTransformRowProps {
  item: TransformItemConfig;
  preview: string;
  orderNumber: number | null;
  onToggle: (id: TransformId) => void;
}

function SortableTransformRow({
  item,
  preview,
  orderNumber,
  onToggle,
}: SortableTransformRowProps) {
  const {
    attributes,
    listeners,
    setNodeRef,
    transform,
    transition,
    isDragging,
  } = useSortable({ id: item.id });

  const meta = TRANSFORM_META[item.id];
  const style = {
    transform: CSS.Transform.toString(transform),
    transition,
  };

  return (
    <div
      ref={setNodeRef}
      style={style}
      className={`group flex items-center gap-2 rounded-lg border px-2 py-1.5 transition-colors ${
        isDragging
          ? "z-20 border-indigo-400 bg-white shadow-md dark:border-indigo-500 dark:bg-zinc-900"
          : item.enabled
            ? "border-zinc-200/90 bg-white hover:border-zinc-300 dark:border-zinc-800 dark:bg-zinc-900/90 dark:hover:border-zinc-700"
            : "border-zinc-200/50 bg-zinc-50/60 opacity-65 hover:opacity-90 dark:border-zinc-800/60 dark:bg-zinc-950/40"
      }`}
    >
      <button
        type="button"
        aria-label={`Reordenar ${meta.label}`}
        className="flex h-6 w-5 shrink-0 cursor-grab items-center justify-center rounded text-zinc-400 hover:bg-zinc-100 hover:text-zinc-600 active:cursor-grabbing dark:text-zinc-500 dark:hover:bg-zinc-800 dark:hover:text-zinc-300"
        {...attributes}
        {...listeners}
      >
        <GripVertical className="h-3.5 w-3.5" />
      </button>

      <button
        type="button"
        role="checkbox"
        aria-checked={item.enabled}
        aria-label={`Incluir ${meta.label}`}
        onClick={() => onToggle(item.id)}
        className={`flex h-4 w-4 shrink-0 items-center justify-center rounded border transition ${
          item.enabled
            ? "border-indigo-600 bg-indigo-600 text-white dark:border-indigo-500 dark:bg-indigo-500"
            : "border-zinc-300 bg-white hover:border-indigo-400 dark:border-zinc-600 dark:bg-zinc-900"
        }`}
      >
        {item.enabled && <Check className="h-3 w-3 stroke-[3]" />}
      </button>

      <button
        type="button"
        onClick={() => onToggle(item.id)}
        className="flex min-w-0 flex-1 items-center gap-1.5 text-left"
      >
        <span
          className={`truncate text-[12px] font-medium ${
            meta.isCodeStyle ? "font-mono" : ""
          } ${
            item.enabled
              ? "text-zinc-900 dark:text-zinc-100"
              : "text-zinc-500 dark:text-zinc-400"
          }`}
        >
          {meta.label}
        </span>
        {orderNumber !== null && (
          <span className="shrink-0 rounded-full bg-indigo-100 px-1.5 py-0.2 text-[10px] font-semibold text-indigo-700 dark:bg-indigo-500/20 dark:text-indigo-300">
            {orderNumber}
          </span>
        )}
      </button>

      <span
        title={`"${PREVIEW_SAMPLE}" → "${preview}"`}
        className="shrink-0 rounded-md bg-zinc-100 px-2 py-0.5 font-mono text-[10.5px] text-zinc-600 dark:bg-zinc-800/90 dark:text-zinc-300"
      >
        {preview}
      </span>
    </div>
  );
}

export function TransformList({
  items,
  previews,
  onChange,
}: TransformListProps) {
  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 4 } }),
    useSensor(KeyboardSensor, {
      coordinateGetter: sortableKeyboardCoordinates,
    })
  );

  const handleDragEnd = (event: DragEndEvent) => {
    const { active, over } = event;
    if (!over || active.id === over.id) return;

    const oldIndex = items.findIndex((i) => i.id === active.id);
    const newIndex = items.findIndex((i) => i.id === over.id);
    if (oldIndex === -1 || newIndex === -1) return;

    onChange(arrayMove(items, oldIndex, newIndex));
  };

  const handleToggle = (id: TransformId) => {
    onChange(
      items.map((item) =>
        item.id === id ? { ...item, enabled: !item.enabled } : item
      )
    );
  };

  const enabledItems = items.filter((item) => item.enabled);
  const orderMap = new Map<TransformId, number>();
  enabledItems.forEach((item, idx) => orderMap.set(item.id, idx + 1));

  return (
    <section className="rounded-xl border border-zinc-200/80 bg-zinc-50/70 p-3 dark:border-zinc-800 dark:bg-zinc-900/60">
      <div className="mb-2 flex items-center justify-between">
        <div className="flex items-center gap-1.5">
          <ListOrdered className="h-3.5 w-3.5 text-indigo-600 dark:text-indigo-400" />
          <h2 className="text-[12px] font-semibold tracking-tight text-zinc-800 dark:text-zinc-200">
            Secuencia de transformaciones
          </h2>
        </div>
        <span className="text-[10.5px] text-zinc-500 dark:text-zinc-400">
          Ejemplo:{" "}
          <span className="font-mono text-zinc-700 dark:text-zinc-300">
            &ldquo;{PREVIEW_SAMPLE}&rdquo;
          </span>
        </span>
      </div>

      <DndContext
        sensors={sensors}
        collisionDetection={closestCenter}
        onDragEnd={handleDragEnd}
      >
        <SortableContext
          items={items.map((item) => item.id)}
          strategy={verticalListSortingStrategy}
        >
          <div className="space-y-1.5">
            {items.map((item) => (
              <SortableTransformRow
                key={item.id}
                item={item}
                preview={previews[item.id] ?? ""}
                orderNumber={orderMap.get(item.id) ?? null}
                onToggle={handleToggle}
              />
            ))}
          </div>
        </SortableContext>
      </DndContext>

      {enabledItems.length === 0 ? (
        <div
          role="alert"
          className="mt-2.5 flex items-center gap-1.5 rounded-lg border border-amber-300/80 bg-amber-50 px-2.5 py-1.5 text-[11px] text-amber-900 dark:border-amber-500/30 dark:bg-amber-950/40 dark:text-amber-200"
        >
          <AlertTriangle className="h-3.5 w-3.5 shrink-0 text-amber-600 dark:text-amber-400" />
          <span>
            Selecciona al menos una transformación. Con la lista vacía, el atajo
            no modificará texto.
          </span>
        </div>
      ) : (
        <div className="mt-2.5 rounded-lg bg-zinc-100/90 px-2.5 py-2 text-[10.5px] leading-relaxed text-zinc-600 dark:bg-zinc-950/60 dark:text-zinc-400">
          <span className="font-semibold text-zinc-700 dark:text-zinc-300">
            Ciclo actual:{" "}
          </span>
          {enabledItems.map((item) => (
            <span key={item.id}>
              <span className="font-medium text-zinc-800 dark:text-zinc-200">
                [{TRANSFORM_META[item.id].label}]
              </span>
              <span className="mx-1 text-zinc-400">→</span>
            </span>
          ))}
          <span className="font-medium text-indigo-700 dark:text-indigo-300">
            [Texto original]
          </span>
        </div>
      )}
    </section>
  );
}
