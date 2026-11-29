# Text Cycler (Tauri v2 + Rust)

## 1. Resumen y Alcance

Aplicación de escritorio multiplataforma (macOS, Windows, Linux) construida sobre Tauri v2 (Rust backend + React/TypeScript frontend). Permite al usuario seleccionar texto en cualquier ventana del sistema operativo (editores de código como VS Code, navegadores, terminales, clientes de chat, etc.) y presionar un atajo de teclado global para ciclar el texto seleccionado a través de una secuencia configurable de transformaciones de formato.

### 1.1 Principio de Ciclo Reversible (Invariante Central)

- Cada vez que inicia una nueva sesión de transformación sobre un texto seleccionado, ese texto exacto se guarda en memoria como `original_text`.
- Todas las transformaciones habilitadas se calculan siempre tomando como fuente `original_text` (nunca encadenando la salida de un paso como entrada del siguiente).
- El ciclo tiene longitud `N + 1`, donde `N` es la cantidad de transformaciones habilitadas:
  - Pulsación `1 .. N`: Aplica la transformación `i` sobre `original_text`.
  - Pulsación `N + 1`: Restaura `original_text` exactamente como estaba al inicio (incluyendo espacios, mayúsculas y caracteres originales).
  - Pulsación `N + 2`: Reinicia en la transformación `1`.

**Ejemplo con 3 transformaciones activas (`Sin espacios`, `camelCase`, `Capitalizar palabras`):**

- Texto seleccionado: `"hola mundo cruel"` (`original_text`)
- Pulsación 1 → `"holamundocruel"`
- Pulsación 2 → `"holaMundoCruel"`
- Pulsación 3 → `"Hola Mundo Cruel"`
- Pulsación 4 → `"hola mundo cruel"` (regresa al estado original)
- Pulsación 5 → `"holamundocruel"`

**Caso borde — Texto ya transformado previamente:** Si el usuario selecciona `"holamundocruel"` (sin espacios), ese valor pasa a ser `original_text`. Las transformaciones se evalúan sobre `"holamundocruel"` y al cerrar el ciclo vuelve a `"holamundocruel"` (nunca inventa espacios donde no existían).

## 2. Arquitectura del Sistema

### 2.1 Stack Tecnológico

- **Core / Backend:** Rust (Edition 2021) + Tauri v2 (`tauri`)
- **Plugins Oficiales Tauri v2:**
  - `tauri-plugin-global-shortcut`: Registro y detección de conflictos de atajos globales.
  - `tauri-plugin-clipboard-manager`: Lectura y escritura del portapapeles.
  - `tauri-plugin-store`: Persistencia local de configuración en JSON.
  - `tauri-plugin-autostart`: Inicio automático con el sistema operativo.
- **Simulación de Teclado / Selección OS:** `enigo` (crate de Rust multiplataforma para emitir `Ctrl+C`/`Cmd+C` y `Ctrl+V`/`Cmd+V` de forma controlada).
- **Frontend (UI de Configuración):** React 19 + TypeScript + Tailwind CSS + `@dnd-kit/core` + `@dnd-kit/sortable` (para reordenar transformaciones).

### 2.2 Diagrama de Flujo de Ejecución (Hotpath)

```text
[Atajo Global Presionado]
        │
        ▼
┌───────────────────────────────┐
│ 1. Respaldar portapapeles     │  (Solo si es inicio de ciclo o no hay sesión activa)
│    actual (Clipboard Backup)  │
└───────────────┬───────────────┘
                ▼
┌───────────────────────────────┐
│ 2. Simular Copy (Ctrl/Cmd+C)  │
│    + espera determinista      │
└───────────────┬───────────────┘
                ▼
┌───────────────────────────────┐
│ 3. Leer texto capturado       │──► Si está vacío: abortar y restaurar portapapeles
└───────────────┬───────────────┘
                ▼
┌───────────────────────────────┐
│ 4. Evaluar Sesión de Ciclo    │
│    ¿captured == last_output   │
│     && dentro de ventana?     │
│    ├─ SÍ: step = (step+1)%(N+1)│
│    └─ NO: original = captured │
│           step = 1            │
└───────────────┬───────────────┘
                ▼
┌───────────────────────────────┐
│ 5. Calcular salida desde      │
│    `original_text` y `step`   │
└───────────────┬───────────────┘
                ▼
┌───────────────────────────────┐
│ 6. Escribir salida en         │
│    portapapeles + Simular     │
│    Paste (Ctrl/Cmd+V)         │
└───────────────┬───────────────┘
                ▼
┌───────────────────────────────┐
│ 7. Restaurar portapapeles     │
│    original tras delay seguro │
└───────────────────────────────┘
```

## 3. Reglas de Negocio y Lógica de Dominio (Rust)

### 3.1 Tokenización y Normalización de Texto

Antes de aplicar cualquiera de las transformaciones (excepto al restaurar `original_text` en `step == 0`), el motor extrae palabras (tokens) de `original_text`:

- **Separación de tokens:**
  - Divide por espacios en blanco (`\s+`), guiones (`-`), guiones bajos (`_`), puntos (`.`) y barras (`/`).
  - Detecta fronteras internas en `camelCase` o `PascalCase` si el texto original venía así (ej. `"miVariableNueva"` → `["mi", "Variable", "Nueva"]`).
- **Opción de Normalización (`normalize_special_chars: bool`, default: `true`):**
  - `true` (por defecto): Convierte caracteres diacríticos a su equivalente ASCII (`á→a`, `é→e`, `í→i`, `ó→o`, `ú→u`, `ü→u`, `ñ→n`, `ç→c`) mediante descomposición Unicode NFD + filtrado de marcas combinadas (`Nonspacing_Mark`), y elimina puntuación residual no alfanumérica.
  - `false`: Conserva tildes, `ñ` y caracteres alfanuméricos Unicode intactos, eliminando únicamente los delimitadores estructurales (espacios, `-`, `_`, `.`, `/`).

### 3.2 Catálogo de Transformaciones Incorporadas

| ID | Nombre UI | Habilitada por defecto | Regla de Transformación (sobre tokens de `original_text`) | Ejemplo (`"canción rápida"`) |
| --- | --- | --- | --- | --- |
| `no_spaces` | Sin espacios | `true` (1°) | Une todos los tokens sin separador preservando capitalización relativa (o en minúsculas si está normalizado). | `cancionrapida` |
| `camel_case` | `camelCase` | `true` (2°) | Primer token en minúsculas; tokens siguientes con primera letra mayúscula y resto minúsculas, unidos sin espacios. | `cancionRapida` |
| `title_case` | Capitalizar palabras | `true` (3°) | Primera letra de cada token en mayúscula y resto en minúsculas, unidos por un espacio (`" "`). | `Cancion Rapida` |
| `snake_case` | `snake_case` | `false` (4°) | Todos los tokens en minúsculas unidos por guion bajo (`_`). | `cancion_rapida` |
| `kebab_case` | `kebab-case` | `false` (5°) | Todos los tokens en minúsculas unidos por guion medio (`-`). | `cancion-rapida` |
| `pascal_case` | `PascalCase` | `false` (6°) | Todos los tokens con primera letra mayúscula y resto minúsculas, unidos sin espacios. | `CancionRapida` |
| `upper_snake` | `CONSTANT_CASE` | `false` (7°) | Todos los tokens en MAYÚSCULAS unidos por guion bajo (`_`). | `CANCION_RAPIDA` |

### 3.3 Gestión de Estado del Ciclo (`CycleState`)

```rust
pub struct CycleSession {
    pub original_text: String,
    pub last_emitted_text: String,
    pub current_step: usize, // 0 = original_text, 1..=N = transformaciones activas
    pub updated_at: std::time::Instant,
}
```

- **Continuidad del ciclo:** Pertenece a la sesión activa si y solo si:
  1. Existe una `CycleSession` previa.
  2. `captured == session.last_emitted_text`.
  3. Han pasado menos de 15 segundos desde `session.updated_at`.
- **Validación de lista vacía:** Si el usuario desmarca todas las transformaciones en la UI, la app muestra una advertencia visual y el atajo no realiza modificaciones.

### 3.4 Estrategia de Portapapeles

- Respaldo de portapapeles previo (`previous_clipboard`).
- Marcador temporal antes de simular Copy para detectar con certeza si había texto seleccionado.
- Restauración del portapapeles original tras un delay seguro de 150 ms después de Paste (configurable mediante toggle en UI).
- `tokio::sync::Mutex` para serializar ejecuciones concurrentes.

## 4. Atajo de Teclado Global y Validación de Conflictos

- **Windows / Linux:** `Ctrl+Alt+Shift+T`
- **macOS:** `Super+Alt+Shift+T` (`Cmd+Option+Shift+T`)
- **Grabador en tiempo real:** Suspende temporalmente el atajo activo mientras graba, valida estructura (al menos un modificador + tecla principal, rechaza combinaciones reservadas críticas del OS) y valida registro contra el OS con rollback automático en caso de conflicto.

## 5. Especificación de Interfaz de Usuario (UI)

Ventana compacta (`460px × 640px`), estilo nativo moderno con soporte automático Claro/Oscuro:

- Header + Switch maestro (Activo / Pausado)
- Banner de permisos de Accesibilidad en macOS si `AXIsProcessTrusted()` es `false`
- Grabador de atajo global con botón "Cambiar atajo" y "Restaurar por defecto"
- Lista ordenable con drag-and-drop, checkboxes, ejemplo en vivo y vista previa dinámica del ciclo
- Opciones generales (Normalizar caracteres especiales, Inicio automático, Restaurar portapapeles)
- System Tray: cerrar ventana oculta en segundo plano; menú con Abrir configuración, Pausar/Reanudar atajo, Salir.

## 6. Consideraciones por Sistema Operativo

- **macOS:** Verificación de Accesibilidad con `macos-accessibility-client` y botón directo a Ajustes del Sistema → Privacidad y seguridad → Accesibilidad.
- **Windows:** Tiempos deterministas (35 ms post-Copy y 40 ms pre-Paste) y liberación lógica de modificadores antes de inyectar teclas.
- **Linux:** Soporte completo en X11 y XWayland; en Wayland moderno se recomienda el portal `org.freedesktop.portal.GlobalShortcuts` cuando esté disponible en el entorno.
