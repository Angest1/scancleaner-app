---
name: ui-design
description: Interfaz de ScanCleaner - tokens duales, Bento y launcher, movimiento, accesibilidad y rendimiento de vistas virtualizadas y Canvas. Read before touching `src/components/`, `src/pages/`, `src/styles/tokens.css`, `src/styles/motion.css`, `src/styles.css`, `src/lib/theme.ts`, `DESIGN.md` or any animation.
metadata:
  kind: project
  extends: design-baseline
---

# Interfaz y diseño (ui-design)

## Purpose and scope

Superficie en modo `Operate` con bienvenida tipo launcher, tema claro y oscuro autodetectado, en los idiomas de `locales/`. `DESIGN.md` es la autoridad máxima; `AGENTS.md` fija el orden entre skills. Este documento registra cómo está hecho y dónde se aparta.

## Files

```
DESIGN.md                            dirección visual, tokens y movimiento
src/styles/tokens.css                tokens claros y oscuros
src/styles/motion.css                curvas, duraciones y reduced motion
src/styles/entrance.css              entradas: vistas, listas, avisos y gráficos
src/styles/startup.css               splash
src/styles.css                       utilidades y superficies neumórficas
src/lib/theme.ts                     tema y persistencia
locales/                             textos por idioma; `index.json` es el registro
src/lib/i18n.ts                      i18next, idioma activo y números
src/lib/messages.ts                  `tx()`: textos que envía el motor
src/lib/labels.ts                    nombres de los códigos del motor y del log
src/lib/format.ts                    tamaños, fechas y porcentajes en el idioma activo
src/components/settings/             idioma (Ajustes)
src/components/search/               búsqueda global (`Ctrl+F`): barra, filtros, lista virtualizada, acciones y guardadas
src/hooks/useSearch.ts               debounce de 150 ms, descarta respuestas viejas y pide filas por página
src/components/duplicates/           alcance, grupos virtualizados y diálogo de hardlinks
src/hooks/useDuplicates.tsx          escaneo de duplicados, en un proveedor alrededor de `App`
src/lib/searchModel.ts               consulta vacía, tamaños, fechas y `dropNested`
src/test/setup.ts                    las pruebas corren en español
src/components/ui/                   primitivos
src/components/home/                 launcher y Bento
src/components/ui/FormFields.tsx     casillas, números y grupos de formulario
src/components/scheduled/            limpieza programada (Ajustes)
src/components/background/            diálogos de cierre y salida, y «Segundo plano» (Ajustes)
src/components/gaming/               limpieza, ajustes y checklist de Gaming
src/hooks/useOnWindowFocus.ts        relee al recuperar el foco
src/hooks/useEntrance.ts             entrada de una lista, una vez por filtro
src/hooks/useSlidingThumb.ts         marcador deslizante de la opción activa
src/hooks/useExitGhost.ts            salida de modales y paneles
src/hooks/usePresence.ts             monta mientras sale
src/lib/motion.ts                    curva y permiso de animación para JS
src/components/ui/SkeletonBlocks.tsx marcadores de carga con la forma del contenido
src/components/history/CleanupRunsPanel.tsx  historial de limpiezas
src/components/TreemapCanvas.tsx     treemap en Canvas 2D
src/components/treemapRenderer.ts    dibujo del treemap
src/components/TreemapLegend.tsx     leyenda del treemap
src/hooks/useThrottledValue.ts       ritmo de los refrescos en vivo
src/components/ui/ScanProgressBar.tsx  avance real de un escaneo
src/components/TopEntriesTable.tsx   tabla virtualizada
src/components/AppSidebar.tsx        barra lateral en pantallas anchas
src/pages/                           vistas
scripts/bench-ui.mjs                 auditoría de compositor y FPS
```

## Rules

- `SearchHost` se queda montado aunque esté cerrado (así conserva la última consulta) y se aparta mientras la vista previa de limpieza está encima. Los filtros se reinician cambiando su `key`, sin efectos. La selección de la búsqueda nunca borra: entrega las rutas a `openCleanupPreview`. Un cambio del índice (`syncRevision`, hasta 4 Hz) repite la misma consulta como mucho cada `SEARCH_REFRESH_MS` y **no** vacía nada: las filas del scroll llegan con la respuesta y se cambian de golpe, la selección se conserva por ruta (`rowKey`) y se descarta lo que ya no es resultado (mientras se comprueba, las acciones esperan: `settling`); solo una consulta nueva (`generation`) la limpia. Vaciar el texto o cerrar lanza una consulta vacía para parar el motor, una página que falla se reintenta un máximo de veces y proteger añade solo los elementos más externos (máximo `MAX_PROTECT_AT_ONCE`).
- Ningún archivo de `src/` supera 400 líneas; los primitivos van en `src/components/ui/`.
- En tareas de UI no se tocan `src/lib/ipc.ts`, `src-tauri/` ni `src/lib/treemapLayout.ts`.
- Ningún texto visible se escribe en el código: clave nueva en `locales/en.json` y `locales/es.json`, y `t("área.clave")`. Frases enteras con variables con nombre, plurales `_one`/`_other` y `<Trans>` si llevan un elemento dentro. Nada de fragmentos unidos.
- Dentro de un componente se usa `useTranslation()`, para que se repinte al cambiar de idioma; una constante de módulo guarda la clave y se traduce al mostrarla. Lo que viene del motor se guarda tal cual y pasa por `tx()` al mostrarlo.
- Números, tamaños y fechas solo con `src/lib/format.ts` o `formatNumber`: nada de `toFixed` ni `toLocaleString` a la vista.
- Solo se animan `transform` (o `translate`/`scale`/`rotate`) y `opacity`; en los gráficos, también el trazo SVG. El parallax y las entradas se apagan con `prefers-reduced-motion` y con `data-reduced-motion`.
- La raíz de toda vista, sección, pestaña o cuadrícula de tarjetas lleva `sc-stagger`; una lista larga, `useEntrance`. `App` no anima la página: si una vista nueva no lo lleva, aparece de golpe.
- Mientras carga se muestra un marcador de `SkeletonBlocks` o `InlineActivityBanner`, y el contenido se monta al llegar: así entra animado aunque la vista ya estuviera abierta. Releer no desmonta lo que ya se ve.
- El índice avisa hasta 4 veces por segundo: una vista que lo sigue usa `useThrottledValue` y no atenúa ni redibuja si los datos no cambian.
- Una barra muestra el avance medido; si no hay medida se mueve sin cifra, nunca un 0 % fijo.
- Lo que aparece dentro de una vista usa `AlertBanner`, `Collapse` o `sc-appear`.
- Las entradas son `@keyframes` con solo `from` y relleno `backwards`.
- Listas largas con `@tanstack/react-virtual`; miles de rectángulos en Canvas, nunca en el DOM.
- Un `Modal` a la vez: `Escape` cierra todos los abiertos. Para confirmar dentro de otro, se sustituye su contenido (`PromoteRuleDialog`). El cierre del `Modal` no se puede vetar.
- Los diálogos que pide la bandeja van en la raíz de `App`, fuera de `homeMounted`: pueden llegar antes que la vista.
- Un campo numérico de Ajustes se guarda al salir de él y solo si es válido. `updateSettings` aplica el cambio en pantalla antes de guardarlo: dos cambios seguidos no se pisan.
- Gaming: sin puntajes ni promesas de rendimiento; toda tarjeta muestra sus fuentes y su estado desconocido. Lo que está dentro de un `Disclosure` cerrado lleva `inert`.
- Fuentes empaquetadas con `@fontsource`; métricas con `tabular-nums`.
- El launcher de `impeccable` (descarga un binario), sus hooks y su modo `live` solo se ejecutan con permiso explícito del usuario en la sesión.

## Control coverage

| ID | Status | Evidence | Notes |
|---|---|---|---|
| DSN-00.1 | met | `DESIGN.md` | |
| DSN-00.2 | met | `AGENTS.md` | Jerarquía de resolución de conflictos |
| DSN-00.3 | partial | `src/styles/tokens.css` | Quedan literales de color fuera de los tokens, sobre todo en `ServiceIcons.tsx`, `format.ts` y gráficos |
| DSN-00.4 | met | `.agents/pingelo.lock` | `install.sh --check` sin diferencias |
| DSN-00.5 | gap | | `--text-muted` queda por debajo de 4.5:1 en ambos temas con los valores de `tokens.css` (claro 3.4-3.7, oscuro 3.6-4.4); `--text-secondary` pasa con 7:1. Los valores de `DESIGN.md` y `tokens.css` no coinciden |
| DSN-00.6 | partial | `src/styles/motion.css` | Excepciones: `transition-[width]` en `AppSidebar.tsx` y `DrivesView.tsx` (sin uso), la altura de `Collapse`, el trazo SVG de los gráficos y `box-shadow` en `styles.css` (esta la pide `DESIGN.md`) |
| DSN-00.7 | met | `AGENTS.md` | Regla de consentimiento para ejecutables |
| DSN-00.8 | met | `AGENTS.md` | Cero regresiones funcionales |
| DSN-00.9 | partial | `scripts/bench-ui.mjs` | Hay auditoría de movimiento; no hay capturas por tema y estado |
| DSN-00.10 | met | `package.json` | Fuentes e iconos empaquetados y CSP sin orígenes externos |

## Tests

`pnpm test`, `pnpm bench:ui` y revisión visual del build en ambos temas.

## Common errors / traps

- Un `useMemo` o un `useEffect` que produce textos debe depender de `t` o de `i18n.language`; si no, queda en el idioma anterior.
- El Canvas del treemap no se repinta solo: su efecto depende de `i18n.language`.

- `DESIGN.md` dice que no hay sidebar fijo, pero `AppSidebar.tsx` se muestra a partir de `xl`. Pregunta cuál manda antes de tocar el layout.
- La CSP no admite etiquetas `<style>` inyectadas: evita librerías CSS-in-JS.
- La raíz mide 13px: `h-11` son 36px. Los tamaños en pantalla ancha (`2xl:`) del sidebar van en píxeles.
- Los colores de `TreemapLegend` repiten los de `treemapRenderer`: cambian juntos. El modo Crecimiento (`growthColors.ts`) añade una flecha y el delta con signo en cada mosaico: el color nunca va solo.
- La vista Cambios (`ChangesView`) pide abrir una carpeta con `requestExplorerFolder` (evento `scancleaner:page` en `useBackgroundRequests`); `App.tsx` e `ipc.ts` están en el límite de 400 líneas: las llamadas del historial viven en `ipcHistory.ts`.
- `@starting-style` no vence a un `transform` en línea: una barra con `style={{ transform }}` no crecía. Usa `sc-bar-grow`.
- Un relleno `both`/`forwards` con `transform` deja atrapado a cualquier `position: fixed` de dentro.
- No mezcles una transición de entrada (`@starting-style`) y `sc-stagger` en el mismo elemento: la transición gana a la animación y parpadea.
- `useExitGhost` copia el nodo: un `<canvas>` dentro de un modal saldría en blanco.
- Un `id` de degradado SVG repetido toma el de la primera copia; si está oculta (sidebar o header), no pinta. Usa `useId`, como `BrandMark`.
- Comprueba siempre los dos temas; las superficies translúcidas cambian el contraste.
- Vista previa (`QuickLookProvider`, `QuickLookPanel`, `previewRow(path)`): una fila de lista se hace previsualizable con `{...previewRow(path)}` (`data-preview-path` + `tabIndex`). Espacio actúa solo con la fila enfocada, nunca en un checkbox, botón, input o diálogo, así que donde Espacio marca la casilla sigue marcándola. Solo hay archivos: carpetas sin atributo. Las flechas recorren las filas pintadas de la lista (virtualizada: la siguiente pulsación encuentra más tras el scroll). El motor es `src-tauri/src/preview/`: no ejecuta nada, y "abrir" nunca se ofrece para ejecutables o scripts. Un PDF muestra su primera página como imagen (`preview/pdf.rs`, `Windows.Data.Pdf`, mismos límites que las imágenes); si no se puede dibujar, miniatura y propiedades.

## Upstream candidates

- [x] `design-baseline`: orden de conflicto entre skills de diseño y consentimiento para ejecutables (promovido en 2.2.0)
