# P1-05 — Integración con el Explorador

- Rama: `phase/p1-05-explorador`
- Agente: `phase-implementer-opus`
- Depende de: —

## Objetivo
Agrega la opción "Analizar con <App>" al menú contextual del Explorador de Windows.

## Reglas de trabajo
- Lee el repo y respeta su stack, sus convenciones, su instalador y su i18n (todo texto nuevo va en `en` y `es`).
- Reutiliza el IPC de instancia única existente.
- NO refactorices; si necesitas tocar lógica existente, detente y pregúntame.
- Lo que no puedas verificar, márcalo con `TODO: verificar`. Deja la app compilando y los tests pasando.

## Funcionamiento
- La entrada aparece sobre carpetas, unidades y el fondo de una carpeta abierta.
- **Mecanismo:**
  - Menú clásico ("Mostrar más opciones"): registra la entrada en `HKCU\Software\Classes` (`Directory\shell`, `Drive\shell`, `Directory\Background\shell`), sin necesidad de admin.
  - Menú moderno de Windows 11 (primer nivel): investiga y documenta lo que requiere (`IExplorerCommand` + identidad de paquete). Impleméntalo solo si es viable con el empaquetado actual; si no, déjalo documentado como mejora futura y avísame.
- Al hacer clic: si la app ya está abierta, enfoca la ventana y navega a esa ruta por IPC; si no, la abre directamente en esa ruta.
- El texto del menú sale en el idioma de la app y se actualiza al cambiar de idioma.
- Interruptor "Integración con el Explorador" en la configuración (default activado al instalar). El desinstalador elimina las entradas.

## Tests
- El registro y el desregistro de las entradas (mockea el registro).
- La ruta llega correctamente por IPC, incluidas rutas con espacios, Unicode y rutas largas.
- Desactivar la opción elimina todas las entradas.

## Al terminar
Resumen con: los archivos modificados, el estado del menú de Windows 11 y los `TODO: verificar`.
