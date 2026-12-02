# ScanCleaner — Protocolo del Servicio Opcional de Indexación y Modelo de Seguridad

Para ofrecer velocidad de lectura directa de la MFT y sincronización incremental con el USN Change Journal **sin pedir UAC cada vez que se abre la app**, ScanCleaner incluye un servicio opcional de Windows estrictamente de **solo lectura de metadatos**.

---

## 1. Binario de servicio separado

El servicio es un ejecutable propio, `scancleaner-index-service.exe`, compilado sin Tauri ni WebView2 (`--no-default-features --features index-service`). `pnpm tauri build` lo compila antes que la app (`pnpm build:service`) y la app lo lleva **incrustado**: no se copia ningún archivo desde una carpeta del usuario. `build.rs` rechaza un servicio que importe `WebView2Loader.dll`.

Al pulsar **Instalar servicio** desde **Ajustes**:
1. Se solicita elevación UAC **una sola vez**. La app espera el resultado y muestra el motivo si falla.
2. Se retira cualquier versión anterior, incluida la antigua de `%ProgramData%\ScanCleaner\`.
3. Se crea `C:\Program Files\ScanCleaner Index Service\` con una lista de acceso protegida (SYSTEM y Administradores, control total; Usuarios, lectura y ejecución). La carpeta y el binario se comprueban: propietario administrativo, sin enlaces y sin permisos de modificación para nadie más. Si no se cumple, no se instala nada.
4. El binario se escribe con creación exclusiva y se relee para comprobar que coincide con el incrustado.
5. Se registra `ScanCleanerIndexService` con `--service --allowed-sid <SID>` y un único privilegio (`SeChangeNotifyPrivilege`), y se espera a que esté en ejecución. Si algo falla, se deshace.

Al desinstalar, se detiene el servicio y se espera, se elimina el registro y se espera, y se borra el binario y su carpeta. Los archivos que no son del servicio nunca se borran: se informa de ellos.

La cuenta sigue siendo `LocalSystem` porque Windows solo concede handles de volumen en crudo a SYSTEM y Administradores.

Si el servicio **no** está instalado, no responde, no se puede verificar o es de otra versión, ScanCleaner usa la ruta de respaldo paralela (`FallbackWorkStealing`).

---

## 2. Seguridad del Named Pipe y garantías de solo lectura

- **Nombre del pipe:** `\\.\pipe\ScanCleanerIndexSvc_v4` (el número es `PROTOCOL_VERSION`). La primera instancia se crea en exclusiva (`FILE_FLAG_FIRST_PIPE_INSTANCE`) y siempre hay una instancia a la escucha, así que el nombre nunca queda libre mientras el servicio corre.
- **ACL estricta (SDDL):**
  ```text
  O:SYG:SYD:P(D;;GA;;;NU)(A;;GA;;;SY)(A;;0x0012019b;;;<USER_SID>)
  ```
  El usuario puede leer y escribir, pero no crear instancias, cambiar permisos ni tomar posesión. Se deniegan los inicios de sesión de red y se rechazan clientes remotos (`PIPE_REJECT_REMOTE_CLIENTS`). Solo se acepta el SID de **una cuenta de usuario**; los grupos se rechazan.
- **Cliente autenticado por Windows:** el servidor compara el SID del token del cliente con el autorizado. El cliente solo permite que lo identifiquen (`SECURITY_IDENTIFICATION`).
- **Servidor verificado:** antes de enviar nada, la app comprueba que el pipe es propiedad de SYSTEM y que lo sirve el proceso que el SCM declara para el servicio.
- **Límites:** 4 clientes a la vez y un solo escaneo MFT. Plazos: 5 s para la solicitud, 60 s para la respuesta y 10 min para un escaneo, que se cancela si el cliente se va, deja de leer su avance durante 5 s o el servicio se detiene.
- **Solo lectura:** `ServiceRequest` (`src-tauri/src/service/protocol.rs`) **no contiene ninguna operación de escritura, borrado, renombrado ni ejecución**. El servicio solo abre volúmenes con `FILE_READ_DATA | FILE_READ_ATTRIBUTES` y no crea archivos temporales.
- **Validación de frames:**
  - Framing: longitud `u32` little-endian (4 bytes) + payload JSON UTF-8.
  - Solicitud máxima: **`4096` bytes** (`MAX_REQUEST_FRAME_BYTES`), comprobada antes de reservar memoria.
  - Respuesta máxima: **`128 MB`** (`MAX_RESPONSE_FRAME_BYTES`).
  - Se rechazan letras de unidad no ASCII, `start_usn < 0`, campos u operaciones desconocidos y JSON malformado.
- **Auditoría:** arranque, parada, instalación, rechazos y fallos quedan en el registro de eventos *Aplicación* (origen `ScanCleanerIndexService`), con un máximo de 30 registros por minuto.

---

## 3. Especificación de mensajes (`PROTOCOL_VERSION = 4`)

La versión 4 no cambia los mensajes: el snapshot que envía `scan_mft` pasa a ser el formato 2 (`docs/INDEX_FORMAT.md`, con los atributos oculto y sistema). Como el nombre del pipe lleva la versión, un servicio instalado de la versión 3 sigue escuchando en `ScanCleanerIndexSvc_v3` y la app **no le envía nada**: no cuenta como activo (`ping_service` es falso, no se usa para escanear ni para leer el USN) y no provoca reescaneos completos adicionales, porque la app se comporta como si no hubiera servicio. Solo comprueba que esa tubería existe (`WaitNamedPipeW`, sin conectar) para avisar: `IndexingServiceStatus.outdated` activa en Ajustes la etiqueta «Versión antigua» y el botón «Reinstalar servicio» (1 UAC), y el escaneo inicial añade la nota `scan.note.serviceOutdated`. Instalar y desinstalar desde Ajustes funcionan igual con el servicio antiguo presente porque solo usan el SCM, no el pipe. Si el servicio actual envía un snapshot de una versión que la app no entiende, el error se escribe en el registro de diagnóstico y el escaneo cae a la ruta de respaldo.

### Solicitudes (`ServiceRequest`)

| `op` | Campos | Descripción |
|---|---|---|
| `ping` | *(ninguno)* | Comprueba disponibilidad del servicio, versión de protocolo y flag `read_only: true` |
| `query_usn_journal` | `drive_letter: char` | Ejecuta `FSCTL_QUERY_USN_JOURNAL` y devuelve `UsnJournalID`, `FirstUsn`, `NextUsn`, `LowestValidUsn` |
| `read_usn_records` | `drive_letter: char`, `journal_id: u64`, `start_usn: i64` | Ejecuta `FSCTL_READ_USN_JOURNAL` y devuelve lista de `UsnEvent` + `next_usn` |
| `scan_mft` | `drive_letter: char`, `include_ads: bool` | Escanea la `$MFT` del volumen en solo lectura, serializa en memoria un snapshot `SCIDX001` comprimido con LZ4 y lo transmite como frame binario tras la cabecera `MftSnapshotReady` |

### Respuestas (`ServiceResponse`)

| `status` | Campos | Descripción |
|---|---|---|
| `pong` | `protocol_version`, `read_only` | Confirmación de salud del servicio |
| `usn_journal` | `info: UsnJournalInfo` | Metadatos actuales del USN Change Journal |
| `usn_records` | `events: Vec<UsnEvent>`, `next_usn: i64` | Deltas USN desde `start_usn` |
| `scan_progress` | `processed`, `total`, `files` | Avance de `scan_mft`: registros de la `$MFT` leídos, total y archivos. Llegan cero o más, como mucho uno cada 200 ms, antes de la respuesta final |
| `mft_snapshot_ready` | `payload_bytes`, `usn_journal_id`, `last_usn` | Precede a un frame binario de `payload_bytes` con el snapshot `SCIDX001` |
| `error` | `code`, `message` | Error estructurado sin cierre abrupto del servidor |

---

## 4. Preservación de seguridad en borrado (`isProtected()`)

El servicio de indexación nunca ejecuta borrados. Todas las operaciones destructivas siguen corriendo en el contexto del usuario dentro de la app principal, manteniendo intactas todas las capas de seguridad existentes:
1. Lista negra crítica e inmutable (`ProtectionEngine::is_protected()`), verificada **justo antes de cada rename a `.scancleaner-trash`** y **antes de cada borrado**.
2. Validación de reparse points (`is_reparse_point`) para impedir traversal hacia rutas protegidas vía junctions/symlinks.
3. Vista previa **Dry-run obligatoria** antes de confirmar cualquier limpieza.
4. Registro persistente JSONL de operaciones y resultados (incluyendo espacio estimado vs. real liberado).
5. Cero telemetría por defecto; únicamente logs locales de diagnóstico con niveles (`%LOCALAPPDATA%\ScanCleaner\logs\`).
