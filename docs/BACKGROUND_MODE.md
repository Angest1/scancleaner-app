# Segundo plano y bandeja del sistema

## Los tres modos

| Modo | Cómo se entra | Qué hay en memoria |
|---|---|---|
| **Ventana** | Abrir la app | Ventana, webview e índice |
| **Bandeja** | Cerrar o minimizar (según la configuración), o `scancleaner.exe --background` | Ícono e índice. La ventana y su webview se destruyen |
| **Sin interfaz** | El Programador de tareas lanza `scancleaner.exe --scheduled-clean --profile <id>` | Solo lo que dura la limpieza |

En la bandeja el proceso baja su prioridad de CPU (`BELOW_NORMAL_PRIORITY_CLASS`) y los hilos que siguen el disco usan E/S de fondo. No se usa `PROCESS_MODE_BACKGROUND_BEGIN`: Windows limitaría el conjunto de trabajo y el índice acabaría paginado.

Al restaurar se crea una ventana nueva que lee las unidades y los resúmenes del índice que ya está en memoria (`indexState: "ready"`), sin pantalla de carga. Si el índice aún se está cargando (por ejemplo, justo después de iniciar con Windows), la ventana espera a esa misma carga y no empieza otra.

Con «Mantener el índice actualizado en segundo plano» desactivado, la bandeja guarda el índice, deja de seguir el disco y libera la memoria. Al abrir la ventana se carga y se sincroniza como en un arranque normal.

## Instancia única

Un segundo lanzamiento pide a la primera instancia que muestre su ventana y termina. La petición usa el named pipe de la limpieza programada (`AppRequest::Show`). Si la primera está elevada no sirve el pipe, así que se usa un evento con nombre que no lleva datos.

Si hay otra instancia pero no responde, el segundo proceso avisa y termina. Nunca hay dos.

## Relación con el Programador de tareas

**El Programador de tareas es la única fuente de horarios.** La bandeja no tiene temporizadores de limpieza. Solo lee la próxima fecha y habilita o deshabilita las tareas al pausar. Una prueba (`nothing_here_starts_scheduled_cleanups`) revisa el código de `src-tauri/src/background/` para que siga así.

Cuando se dispara una tarea:

| Estado de la app | Quién limpia |
|---|---|
| Ventana o bandeja | La app: el proceso de la tarea le delega la ejecución por IPC y espera su resultado |
| Cerrada | El propio proceso de la tarea, sin interfaz |
| Otra ejecución en curso | Nadie: sale con código 5 |
| Hay un juego en curso | Nadie: sale con código 6 y deja un reintento |
| Elevada | Nadie: no sirve el pipe y la tarea termina con error. Ya era así antes de la bandeja |

El detalle de la limpieza está en [SCHEDULED_CLEANUP.md](SCHEDULED_CLEANUP.md).

## Cerrar y minimizar

| Acción | «Preguntar» (inicial) | «Minimizar a la bandeja» | «Salir» |
|---|---|---|---|
| X o Alt+F4 | Diálogo con «Recordar mi elección» marcada | Bandeja | Sale |
| Botón `_` | Minimiza. Con «Minimizar a la bandeja en vez de a la barra de tareas», va a la bandeja | Igual | Igual |

- Si el diálogo no llega a mostrarse (la ventana no responde), una segunda X tres segundos después sale.
- Si el ícono no se pudo crear, la app nunca se oculta: cerrar es salir.
- El aviso «ScanCleaner sigue ejecutándose en segundo plano» se muestra una sola vez por usuario.

## Ícono

| Estado | Cuándo |
|---|---|
| Normal | Nada que avisar |
| Trabajando | Sincronizando o limpiando |
| Alerta | Poco espacio en alguna unidad, o la última limpieza falló |

Los íconos se generan con `node scripts/gen-tray-icons.mjs` (16, 20, 24, 32 y 48 px, para barra clara y oscura). El tema sale de `SystemUsesLightTheme` y se actualiza al cambiar.

Si el Explorador se reinicia, el ícono vuelve: `tray-icon` lo registra otra vez al recibir `TaskbarCreated`. Para comprobarlo a mano: con la app en la bandeja, reinicia «Explorador de Windows» desde el Administrador de tareas y verifica que vuelve el ícono y que su menú responde. Probado el 2026-11-29 en Windows 10 22H2 (19045): volvió un solo ícono, con el menú completo, y la app no se reinició.

### Íconos repetidos

Windows conserva el ícono de un proceso que termina sin borrarlo, hasta que el ratón pasa por encima. Las versiones sin modo bandeja terminaban con `process::exit` al recibir `RunEvent::Exit`, antes de que Tauri lo borrara: cada cierre dejaba uno más.

- **Al salir:** se borra con `NIM_DELETE` (`tray_owner::release`). `set_visible(false)` solo lo oculta.
- **Si falla el hilo principal:** lo borra el gancho de pánico.
- **Si el proceso se mata o falla sin pánico:** cada proceso anota su ícono en `%LOCALAPPDATA%\ScanCleaner\tray` y el siguiente arranque borra los que ya no tienen dueño. Hasta entonces puede verse uno.

Los que dejaron versiones anteriores desaparecen al pasar el ratón por encima, al reiniciar el Explorador o al cerrar sesión.

## Menú

- **Limpieza rápida:** calcula lo que se puede liberar con las reglas de nivel seguro del perfil predeterminado y lo muestra en una notificación. Solo limpia si confirmas. La clave de la notificación sirve una vez y muere con el proceso. Aparece en el historial.
- **Ver ítems para revisar:** solo si hay. Abre Limpieza Dev; no borra nada.
- **Pausar limpiezas programadas:** deshabilita las tareas de usuario. La tarea elevada comprueba la pausa al arrancar.

## Alertas de espacio

Se comprueban con la verificación de deriva (cada 60 s), solo en la bandeja y solo en unidades fijas.

- Límite inicial: 10 % o 20 GB, el mayor. Se puede cambiar o desactivar por unidad.
- Una unidad más pequeña que el límite en GB usa solo el porcentaje; si no, siempre estaría «baja».
- Una alerta por unidad cada 24 h, salvo que el espacio libre baje otros 5 puntos.
- «No molestar» lo aplica Windows a las notificaciones.

## Con un juego en curso

Solo en la bandeja, y con la misma detección que la limpieza programada. El estado se pregunta como mucho cada 5 segundos y solo si hay algo pendiente.

- **Reconciliación:** se pausan los lotes de prioridad media y baja. Siguen los que causaste tú. Nada se pierde: quedan en la cola hasta que termina el juego. Una unidad que acumula más de 256 rutas se procesa igualmente, con E/S de fondo.
- **Alertas de espacio:** no se muestran ni se marcan. Si al terminar el juego la unidad sigue baja, avisa la siguiente comprobación.
- **Estimación de lo recuperable:** espera.
- **Notificaciones de limpiezas:** solo las que terminan con error. El resto queda en el historial.

Las notificaciones que responden a algo que acabas de pedir (menú de la bandeja, primer aviso al cerrar) no cambian.

## Iniciar con Windows

Desactivado al instalar. Escribe en `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` el valor `ScanCleaner` con `"<ruta>" --background`.

- Si lo desactivas en el Administrador de tareas, la app lo muestra en Ajustes y no lo reactiva.
- Si eliminas la entrada, la opción se desactiva en el siguiente arranque.
- Si mueves el ejecutable, la ruta se corrige al abrir la app.
- La copia instalada y la portable comparten la entrada: queda la última que la escribió.

## Salir

1. Si hay una limpieza en curso, pregunta: esperar, detener después del ítem actual o cancelar.
2. Detiene los borrados en segundo plano tras el archivo actual y deja de seguir el disco.
3. Guarda el índice. Cada archivo se reemplaza de una vez.
4. Quita el ícono y termina.

Las carpetas `.scancleaner-trash` pendientes se retoman en el siguiente arranque.

Al apagar o cerrar sesión no hay diálogos y se esperan menos de cinco segundos en total. Si no da tiempo a guardar, queda el índice anterior.

## Desactivarlo todo

| Qué | Dónde |
|---|---|
| Bandeja al cerrar | Ajustes → Segundo plano → «Al cerrar la ventana»: Salir |
| Inicio con Windows | Ajustes → Segundo plano → «Iniciar con Windows» |
| Seguimiento del disco | Ajustes → Segundo plano → «Mantener el índice actualizado en segundo plano» |
| Alertas | Ajustes → Segundo plano → «Avisar cuando el espacio libre sea bajo» |
| Limpiezas programadas | Ajustes → Limpieza programada. Se ejecutan aunque la app esté cerrada |
| Cerrar la app ahora | Ícono de la bandeja → Salir |

El desinstalador quita la entrada de inicio si apunta a su copia. La versión portable no tiene desinstalador: desactiva «Iniciar con Windows» antes de borrarla.

## Pendiente de verificar en equipos reales

Marcado en el código con `TODO: verificar`:

- Formato de `StartupApproved` en Windows 11 (no está documentado).
- Los ya anotados en [SCHEDULED_CLEANUP.md](SCHEDULED_CLEANUP.md), entre ellos las notificaciones sin acceso directo en el menú Inicio en Windows 11.
