# P2-03 — Caché de navegadores multi-perfil

- Rama: `phase/p2-03-navegadores`
- Agente: `phase-implementer`
- Depende de: P1-06 (esquema de limpiadores por app)

## Objetivo
Limpia SOLO la caché de los navegadores, en todos sus perfiles, sin tocar los datos del usuario.

## Reglas de trabajo
- Lee el repo y respeta su stack, sus convenciones, el motor de reglas y su i18n (todo texto nuevo va en `en` y `es`).
- Reutiliza el motor de reglas, el esquema de limpiadores por app de P1-06, las precondiciones, `isProtected()` y el pipeline de borrado.
- NO refactorices; si necesitas tocar lógica existente, detente y pregúntame.
- Verifica cada ruta; lo que no puedas verificar va con `enabled: false` y `TODO: verificar`.

## Funcionamiento
- **Navegadores:** Chrome, Edge, Brave (familia Chromium) y Firefox.
- **Perfiles:**
  - Chromium: enumera los perfiles desde el archivo `Local State` de su carpeta `User Data`.
  - Firefox: desde `profiles.ini`.
  - Muestra cada perfil con su nombre visible.
- **Se limpia solo:**
  - Chromium: `Cache`, `Code Cache` y `GPUCache` de cada perfil.
  - Firefox: `cache2` en la carpeta del perfil dentro de `%LOCALAPPDATA%`.
- **NUNCA se limpian:** cookies, historial, contraseñas, sesiones, extensiones, Local Storage, IndexedDB ni Service Workers (romperían sitios y apps web offline).
- **Precondición:** el navegador debe estar cerrado. Si está abierto, omite esa regla y avisa; nunca cierres el navegador por tu cuenta.
- Nivel `seguro`. Se puede agregar a la limpieza programada.

## Tests
- La enumeración de varios perfiles.
- Las carpetas prohibidas nunca se seleccionan (test explícito sobre la lista).
- Con el navegador abierto, la regla se omite.

## Al terminar
Resumen con: los archivos modificados, las rutas verificadas por navegador y los `TODO: verificar`.
