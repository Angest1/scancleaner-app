# Limpieza programada

Opcional y desactivada por defecto. Ejecuta solo reglas seguras, sin ventana, desde el Programador de tareas de Windows. El servicio de indexación sigue siendo de solo lectura y no participa.

## Cómo funciona

1. Al activarla en Ajustes se muestra una vista previa calculada desde el índice. La tarea se registra cuando confirmas.
2. Windows lanza `scancleaner.exe --scheduled-clean --profile <id>` a la hora programada. Si hay un juego, [se pospone](#con-un-juego-en-curso) antes de leer el índice.
3. Si la app está abierta (ventana o [bandeja](BACKGROUND_MODE.md)), la ejecución se delega a ella por un named pipe del usuario y se ve en el indicador de sincronización. Si hay otra ejecución en curso, sale sin hacer nada.
4. Si no, el proceso baja su prioridad de CPU e I/O, carga el índice, aplica los deltas USN, evalúa las reglas, borra con el pipeline existente, encola la reconciliación, mide el espacio real con `GetDiskFreeSpaceEx` y guarda el índice.
5. Escribe en el log existente con `origen: programado` y `perfilId`, guarda el resumen y notifica según el perfil.

La vista previa y la ejecución usan la misma función (`scheduled::evaluate::evaluate_profile`). Antes de borrar, cada elemento se vuelve a comprobar en el disco.

### Códigos de salida

| Código | Resultado |
|---|---|
| 0 | Correcta |
| 3 | Parcial: hubo fallos o se detuvo antes de terminar |
| 4 | Error |
| 5 | Omitida: otra ejecución en curso o no se cumplen las condiciones |
| 6 | Pospuesta: hay un juego en curso |

### Con un juego en curso

Cuenta como juego lo que Windows declara con `SHQueryUserNotificationState`: pantalla completa Direct3D, modo presentación u «ocupado» (cualquier app a pantalla completa, también un vídeo). Si Windows no responde, se considera que no hay juego. No se mira qué procesos hay.

- Se comprueba antes de empezar, después de esperar la inactividad y antes de cada elemento. Lo que falta queda pendiente y el elemento en curso termina.
- La ejecución queda en el historial como «Pospuesta», sin notificación.
- El reintento es una tarea de un solo uso, `retry.<id>`: cada 30 minutos y hasta 4 veces. Se cambia en el perfil (de 5 a 240 minutos; 0 reintentos lo desactiva).
- Si el equipo está apagado a esa hora, se intenta al encenderlo durante las 24 horas siguientes. Después Windows borra la tarea.
- Agotados los reintentos, espera a la siguiente fecha del perfil.
- «Ejecutar ahora» y la limpieza rápida no se posponen: las pediste tú.
- La tarea elevada también se pospone, pero no se reintenta: registrar otra tarea elevada pediría UAC.
- Durante un juego solo se notifican las ejecuciones con error.

No se usa `RestartOnFailure`: en Windows 10 19045 no reintentó al salir con código 6.

## Tareas registradas

Carpeta `\ScanCleaner\`, una o dos tareas por perfil y, mientras haya un reintento pendiente, `retry.<id>`. Esta última tiene los ajustes de la tarea de usuario, los argumentos `--scheduled-clean --profile <id> --retry <1-4>`, un solo disparo con caducidad y `DeleteExpiredTaskAfter`.

| Ajuste | Tarea de usuario `clean.<id>` | Tarea elevada `admin.<id>` |
|---|---|---|
| Argumentos | `--scheduled-clean --profile <id>` | `--scheduled-clean --profile <id> --elevated --plan <hex>` |
| Usuario | El actual, solo con sesión iniciada, sin contraseña | Igual |
| Privilegios | Normales | Los más altos |
| `StartWhenAvailable` | Sí | Sí |
| `WakeToRun` | No | No |
| `DisallowStartIfOnBatteries` | Configurable (sí) | Igual |
| `StopIfGoingOnBatteries` | Configurable (sí) | Igual |
| `RunOnlyIfIdle` | Configurable (sí, `PT10M`) | Igual |
| `StopOnIdleEnd` | Configurable (sí) | Igual |
| `ExecutionTimeLimit` | Configurable (`PT60M`) | Igual |
| `MultipleInstancesPolicy` | `IgnoreNew` | `IgnoreNew` |
| Prioridad | 7 | 7 |
| Permisos de la tarea | Los de Windows | Solo SYSTEM y Administradores la modifican; tú puedes verla y ejecutarla |

Al iniciar, la app repara las tareas que faltan o apuntan a otra ruta y elimina las que sobran, también un reintento de un perfil pausado, borrado o sin reintentos. La tarea elevada no se repara sola: la app avisa, porque exige UAC.

El proceso se detiene por sí mismo al terminar el elemento actual si queda poco para el límite, si vuelves a usar el equipo o si pasa a batería.

## Perfil «Mantenimiento semanal»

Domingo a las 13:00, solo con corriente, con el equipo inactivo 10 minutos, límite de 1 hora, todas las unidades fijas, notifica siempre.

| Regla | Qué limpia |
|---|---|
| `sys-user-temp` | `%TEMP%`: más de 24 h sin modificar y sin usar |
| `sys-crash-dumps` | Volcados de errores del usuario |
| `sys-wer-user` | Informes de error de Windows del usuario |
| `prog-papelera-antigua` | Papelera: elementos con más de 30 días en ella |
| `prog-trash-pendiente` | Carpetas `.scancleaner-trash` pendientes |
| `node-pnpm-store` | `pnpm store prune` |
| `prog-gradle-caches-poda` | Entradas de `build-cache-1` y carpetas por versión con más de 30 días sin uso |
| `prog-docker-builder-poda` | `docker builder prune -f --filter until=168h`, solo si Docker está corriendo |
| `android-gradle-daemon-logs` | Logs del daemon de Gradle con más de 14 días |
| `prog-ide-logs` | Logs de los IDE con más de 14 días |

Ninguna regla gaming va por defecto. Las verificadas en tu versión de Windows se pueden añadir; las de nivel `revisar`, una por una y con confirmación. Hoy no hay ninguna verificada (ver [GAMING.md](GAMING.md)).

Los cachés completos (npm, pip, Composer…) no van por defecto. Puedes añadirlos con un umbral, para que solo se vacíen si superan cierto tamaño.

## Reglas de seguridad fijas

- El nivel `nunca` no se ejecuta jamás.
- El nivel `revisar` solo se informa. Puedes automatizar una regla concreta en un perfil ya guardado, de una en una y con confirmación explícita.
- `isProtected()` se comprueba antes de cada borrado.
- Si un proceso bloqueante está corriendo, la regla se omite y se registra. No se matan procesos ni se lanzan precomandos como `gradle --stop`.
- Una regla con herramienta oficial se omite si la herramienta no está; no se borra su caché en su lugar.
- La antigüedad mínima de `%TEMP%`, Papelera y logs no puede bajar de 24 h aunque se edite el archivo a mano.
- Las reglas nuevas de una actualización no se añaden solas a los perfiles.
- Si la configuración o el archivo de rutas protegidas está dañado, no se borra nada.

## Modelo de seguridad de la tarea elevada

Ejecuta solo reglas con `requiresAdmin`. Es opcional, por perfil, y Windows pide permiso una vez al crearla.

- **Ubicación:** solo se permite si el ejecutable y su carpeta están en Archivos de programa y solo los administradores pueden escribir en ellos. Un ejecutable que otro proceso pueda reemplazar y que corra elevado permite escalar privilegios. El proceso elevado vuelve a comprobarlo en cada ejecución.
- **Instalador actual:** usa `installMode: currentUser`, así que instala en una carpeta del usuario. Con ese instalador, y con la versión portable, la opción aparece deshabilitada con su motivo.
- **Entrada:** las reglas y condiciones viajan en los argumentos de la propia tarea, que solo un administrador puede cambiar. Los archivos del usuario solo pueden detenerla (pausa, desactivación, rutas protegidas).
- **Borrado:** por identificador de archivo, verificado contra la ruta final, sin seguir enlaces. Las variables de entorno no se usan para resolver rutas.
- **Registro propio:** `%ProgramData%\ScanCleaner Scheduled`, de solo lectura para usuarios.

Si cambias el perfil, la tarea elevada conserva las reglas anteriores y la app avisa para que la vuelvas a crear.

## Pausar y desinstalar

- **Pausar:** botón «Pausar» del perfil, o «Pausar limpiezas programadas» en la notificación o en el menú de la bandeja. La tarea queda registrada y deshabilitada.
- **Desactivar:** el interruptor de Ajustes elimina las tareas de usuario y el registro de notificaciones. Los perfiles se conservan.
- **Desinstalar la app:** el desinstalador ejecuta `scancleaner.exe --remove-scheduled-tasks`, que elimina la carpeta `\ScanCleaner\` y el registro de notificaciones. Las actualizaciones no lo ejecutan.
- **Versión portable:** no tiene desinstalador. Desactiva la limpieza programada antes de borrarla, o ejecuta `ScanCleaner.exe --remove-scheduled-tasks`.
- **Tarea elevada:** desmárcala antes de desinstalar. Sin permisos de administrador el desinstalador no puede quitarla. También se elimina a mano en el Programador de tareas, junto con `%ProgramData%\ScanCleaner Scheduled`.

Quedan en `%APPDATA%\ScanCleaner` la configuración y el historial.

## Pendiente de verificar en equipos reales

Marcado en el código con `TODO: verificar`:

- Minutos de inactividad que aplica Windows 10/11 (la app los comprueba por su cuenta).
- Creación de la carpeta de tareas por un usuario estándar con directivas restrictivas.
- Permisos de la tarea elevada en todas las versiones de Windows.
- Retirada del registro `$I` de la Papelera con `IFileOperation`.
- Notificaciones sin acceso directo en el menú Inicio (Windows 11) y desde el proceso elevado.
- Fechas de uso de Gradle en todas sus versiones.
- Detección de Sensor de almacenamiento: por ahora solo se enlaza.
