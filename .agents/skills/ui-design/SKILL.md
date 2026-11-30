---
name: ui-design
description: Interfaz de ScanCleaner - tokens duales, Bento y launcher, movimiento, accesibilidad y rendimiento de vistas virtualizadas y Canvas. Read before touching `src/components/`, `src/pages/`, `src/styles/tokens.css`, `src/styles/motion.css`, `src/styles.css`, `src/lib/theme.ts`, `DESIGN.md` or any animation.
metadata:
  kind: project
  extends: design-baseline
---

# Interfaz y diseño (ui-design)

## Purpose and scope

Superficie en modo `Operate` con bienvenida tipo launcher, tema claro y oscuro autodetectado, en español. `DESIGN.md` es la autoridad máxima; `AGENTS.md` fija el orden entre skills. Este documento registra cómo está hecho y dónde se aparta.

## Files

```
DESIGN.md                            dirección visual, tokens y movimiento
src/styles/tokens.css                tokens claros y oscuros
src/styles/motion.css                curvas, duraciones y reduced motion
src/styles/startup.css               splash
src/styles.css                       utilidades y superficies neumórficas
src/lib/theme.ts                     tema y persistencia
src/components/ui/                   primitivos
src/components/home/                 launcher y Bento
src/components/ui/FormFields.tsx     casillas, números y grupos de formulario
src/components/scheduled/            limpieza programada (Ajustes)
src/components/background/            diálogos de cierre y salida, y «Segundo plano» (Ajustes)
src/components/gaming/               limpieza, ajustes y checklist de Gaming
src/hooks/useOnWindowFocus.ts        relee al recuperar el foco
src/components/history/CleanupRunsPanel.tsx  historial de limpiezas
src/components/TreemapCanvas.tsx     treemap en Canvas 2D
src/components/treemapRenderer.ts    dibujo del treemap
src/components/TopEntriesTable.tsx   tabla virtualizada
src/components/AppSidebar.tsx        barra lateral en pantallas anchas
src/pages/                           vistas
scripts/bench-ui.mjs                 auditoría de compositor y FPS
```

## Rules

- Ningún archivo de `src/` supera 400 líneas; los primitivos van en `src/components/ui/`.
- En tareas de UI no se tocan `src/lib/ipc.ts`, `src-tauri/` ni `src/lib/treemapLayout.ts`.
- Solo se animan `transform` y `opacity`. El parallax y las entradas se apagan con `prefers-reduced-motion`.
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
| DSN-00.6 | partial | `src/styles/motion.css` | Excepciones: `transition-[width]` en `DrivesBento.tsx` y `DrivesView.tsx`, y `box-shadow` en `styles.css` (esta la pide `DESIGN.md`) |
| DSN-00.7 | met | `AGENTS.md` | Regla de consentimiento para ejecutables |
| DSN-00.8 | met | `AGENTS.md` | Cero regresiones funcionales |
| DSN-00.9 | partial | `scripts/bench-ui.mjs` | Hay auditoría de movimiento; no hay capturas por tema y estado |
| DSN-00.10 | met | `package.json` | Fuentes e iconos empaquetados y CSP sin orígenes externos |

## Tests

`pnpm test`, `pnpm bench:ui` y revisión visual del build en ambos temas.

## Common errors / traps

- `DESIGN.md` dice que no hay sidebar fijo, pero `AppSidebar.tsx` se muestra a partir de `xl`. Pregunta cuál manda antes de tocar el layout.
- La CSP no admite etiquetas `<style>` inyectadas: evita librerías CSS-in-JS.
- Comprueba siempre los dos temas; las superficies translúcidas cambian el contraste.

## Upstream candidates

- [x] `design-baseline`: orden de conflicto entre skills de diseño y consentimiento para ejecutables (promovido en 2.2.0)
