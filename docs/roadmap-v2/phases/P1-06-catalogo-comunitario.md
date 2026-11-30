# P1-06 — Catálogo comunitario de limpiadores por app

- Rama: `phase/p1-06-catalogo-comunitario`
- Agente: `phase-implementer`
- Depende de: —

## Objetivo
Abre el motor de reglas a la comunidad: limpiadores por aplicación definidos en archivos declarativos que cualquiera puede aportar con un PR. Los navegadores NO van aquí (son la fase P2-03).

## Reglas de trabajo
- Lee el repo y respeta su stack, sus convenciones, el esquema del motor de reglas y su i18n (todo texto nuevo va en `en` y `es`).
- Reutiliza el motor de reglas, los niveles, las precondiciones, `isProtected()` y el pipeline de borrado.
- NO refactorices; si necesitas cambiar el esquema existente, que sea solo de forma aditiva; si no, detente y pregúntame.
- Lo que no puedas verificar, márcalo con `TODO: verificar`. Deja la app compilando y los tests pasando.

## Formato
- Un archivo por app en `cleaners/apps/<app-id>.yaml` (o JSON, según el estándar del repo), con:
  - `id`, `nombre de la app` y `mantenedores` (usuarios de GitHub).
  - `detección`: carpeta existente, ejecutable o entrada en `Uninstall`. Si la app no está instalada, el limpiador no aparece.
  - `rutas`: siempre con variables de entorno.
  - `nivel`.
  - `precondiciones`: procesos de la app que no deben estar corriendo.
  - `qué se pierde` y `fuente o evidencia`.
- Valídalo con un JSON Schema en el repo.

## Reglas de seguridad (validadas en CI)
- Solo se permiten rutas dentro de `%LOCALAPPDATA%`, `%APPDATA%` o `%TEMP%`, y dentro de la carpeta de la propia app.
- Sin comodines en la raíz de esas carpetas.
- Sin borrado de claves del registro.
- Ninguna ruta puede cruzarse con la lista negra.
- Los `id` deben ser únicos.
- Las contribuciones nuevas entran como nivel `revisar` hasta que un mantenedor las promueva.

## Catálogo inicial
- Discord, Spotify, Microsoft Teams (nuevo), Slack y Zoom: solo carpetas de caché, con rutas verificadas. Lo que no puedas verificar va con `enabled: false`.

## Contribución
- Sección "Adding a cleaner" en `CONTRIBUTING.md`.
- Plantilla de PR con checklist: probé que la app sigue funcionando tras limpiar, adjunté evidencia y las rutas están verificadas.
- Comando `validate-cleaners` + job de CI.

## winapp2.ini (opcional, aparte)
- No incluyas el archivo en el repo. Investiga su licencia y documéntala con `TODO: verificar`.
- Permite que el usuario importe su propio archivo:
  - Solo entradas de archivos (nunca de registro).
  - Todas importadas como nivel `revisar`.
  - Etiquetadas con el origen "winapp2 (comunidad)".
  - Sujetas a las mismas validaciones de rutas.

## Tests
- El schema rechaza rutas fuera de las raíces permitidas, rutas que cruzan con la lista negra e `id` duplicados.
- Un limpiador no aparece si la app no está instalada.
- Las precondiciones bloquean la limpieza si el proceso está corriendo.
- La importación de winapp2 ignora las entradas de registro.

## Al terminar
Resumen con: los archivos modificados, los limpiadores activos y deshabilitados, y los `TODO: verificar`.
