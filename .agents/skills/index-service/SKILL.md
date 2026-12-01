---
name: index-service
description: Servicio opcional de indexación MFT/USN y elevación UAC de ScanCleaner - instalación, named pipe, protocolo de solo lectura y relanzamiento como administrador. Read before touching `src-tauri/src/service/`, `src-tauri/src/elevation/mod.rs`, `ServiceRequest`, `build_pipe_sddl`, `verify_admin_only`, `verify_server`, `install_service_elevated`, `relaunch_as_admin`, `parse_startup_args`, `PIPE_NAME` or the `index-service` build.
metadata:
  kind: project
  extends: local-privilege-ipc
---

# Servicio de indexación y elevación (index-service)

## Purpose and scope

La app corre como usuario normal. Dos caminos, ambos opcionales, usan más privilegios: relanzar la app como administrador, o instalar el servicio de solo lectura que lee la MFT y el USN Journal. Sin ellos se usa `FallbackWorkStealing`. La especificación está en `docs/SERVICE_PROTOCOL.md`.

## Files

```
src-tauri/src/bin/index_service.rs           binario privilegiado, compilado sin la feature gui
src-tauri/src/service/windows_service.rs     entrada del SCM, argumentos, auditoría
src-tauri/src/service/server.rs              servidor: plazos, límites, autenticación del cliente
src-tauri/src/service/pipe.rs                E/S asíncrona con plazo y cancelación
src-tauri/src/service/protocol.rs            operaciones, límites, SID, SDDL, framing
src-tauri/src/service/client.rs              cliente de la app y verificación del servidor
src-tauri/src/service/security.rs            SID, descriptores y comprobación de permisos
src-tauri/src/service/installer.rs           instalación y desinstalación
src-tauri/src/service/eventlog.rs            registro de eventos con límite de frecuencia
src-tauri/src/startup.rs                     argumentos de arranque y relanzamiento
src-tauri/src/elevation/mod.rs               detección de elevación y relanzamiento
src-tauri/src/desktop.rs                     arranque de la app de escritorio
src-tauri/src/scanner/mft.rs                 lectura de la MFT
src-tauri/src/index/usn.rs                   lectura del USN Journal
src-tauri/src/index/snapshot.rs              snapshot en memoria y en disco
src-tauri/build.rs                           incrusta el servicio y rechaza WebView2
src-tauri/tests/service_pipe_tests.rs        servidor real en el proceso de prueba
src-tauri/tests/engine_and_sync_tests.rs     pruebas del protocolo
docs/SERVICE_PROTOCOL.md                     especificación
```

## Rules

- El protocolo solo lee metadatos. No se añaden operaciones que escriban, borren, renombren, lancen procesos ni lean contenido de archivos.
- El binario privilegiado se compila sin `gui`. Un módulo que use Tauri va detrás de esa feature.
- Toda operación del pipe lleva plazo. Nada bloquea sin poder cancelarse con `StopSignal`.
- `scan_progress` lo escribe solo el hilo que vigila el escaneo: el pipe admite una operación a la vez y el escaneo nunca espera al cliente.
- El cliente llama a `verify_server` antes de enviar nada; el servidor compara el SID del token antes de interpretar la solicitud.
- El instalador usa carpetas conocidas, nunca variables de entorno, y no borra archivos que no puso.
- Un cambio de mensajes sube `PROTOCOL_VERSION` y el nombre del pipe, y actualiza `docs/SERVICE_PROTOCOL.md` en el mismo cambio.
- El inicio con Windows ya no está aquí: `src-tauri/src/background/autostart.rs`. `--minimized-tray` se acepta como `--background` por las entradas antiguas.
- La app debe funcionar igual si el servicio no existe, no responde o es de otra versión. El snapshot que envía el servicio es el de `index/snapshot.rs` (`SNAPSHOT_VERSION`); si la app lo rechaza por versión, `scanner/mod.rs` cae a la ruta de respaldo y deja el motivo en el registro. Un cambio del formato del snapshot sube `SNAPSHOT_VERSION` **y** `PROTOCOL_VERSION` con el pipe (un servicio viejo seguiría enviando el formato anterior), añade el pipe anterior a `LEGACY_PIPE_NAMES` (solo se mira si existe, nunca se le envía nada: `outdated` avisa en Ajustes) y actualiza `docs/INDEX_FORMAT.md` y `docs/SERVICE_PROTOCOL.md`.

- La limpieza programada no pasa por el servicio. Sus argumentos (`--scheduled-clean`, con `--retry <1-4>` en un reintento, `--register-elevated-task`…) se interpretan en `startup.rs` con forma exacta; los verbos elevados salen antes de cargar nada escrito por el usuario (`desktop.rs`).

## Control coverage

| ID | Status | Evidence | Notes |
|---|---|---|---|
| DSK-02.1 | met | `src-tauri/src/elevation/mod.rs` | `asInvoker` y UAC bajo demanda |
| DSK-02.2 | partial | `src-tauri/src/bin/index_service.rs` | Binario propio sin UI y con un solo privilegio (suficiente para MFT y USN, comprobado); sigue siendo LocalSystem porque la lectura en crudo del volumen lo exige |
| DSK-02.3 | met | `src-tauri/src/service/security.rs` | `verify_admin_only` en carpeta y binario, en `Program Files` |
| DSK-02.4 | met | `src-tauri/build.rs` | Rechaza WebView2; además `SetDefaultDllDirectories` y carpeta solo de administradores |
| DSK-02.5 | partial | `src-tauri/src/service/installer.rs` | Binario incrustado y releído tras escribirlo; el ejecutable que se eleva no está firmado y vive en una carpeta del usuario |
| DSK-02.6 | met | `src-tauri/tests/service_pipe_tests.rs` | `production_access_list_lets_the_user_connect_but_not_serve_the_name` |
| DSK-02.7 | met | `src-tauri/tests/service_pipe_tests.rs` | `second_server_cannot_claim_a_name_in_use` y `client_refuses_a_server_that_is_not_the_registered_service` |
| DSK-02.8 | met | `src-tauri/tests/service_pipe_tests.rs` | `client_whose_token_is_not_the_allowed_user_gets_nothing` |
| DSK-02.9 | met | `src-tauri/tests/engine_and_sync_tests.rs` | `service_protocol_is_strictly_read_only_and_enforces_acl_and_framing` |
| DSK-02.10 | met | `src-tauri/tests/service_pipe_tests.rs` | `oversized_truncated_and_unknown_frames_are_rejected` |
| DSK-02.11 | met | `src-tauri/tests/service_pipe_tests.rs` | `silent_clients_neither_block_others_nor_hold_their_slot` |
| DSK-02.12 | met | `src-tauri/src/service/pipe.rs` | `SECURITY_IDENTIFICATION`, handles no heredables y snapshot en memoria, sin temporales |
| DSK-02.13 | met | `src-tauri/src/service/client.rs` | `ping_service` exige la misma versión; si no, se usa la ruta de respaldo |
| DSK-02.14 | met | `src-tauri/src/startup.rs` | Verbos exactos, SID de usuario y unidad validados |
| DSK-02.15 | partial | `src-tauri/src/service/installer.rs` | Migración desde la versión antigua e instalación comprobadas en un equipo el 2026-11-29; falta comprobar la desinstalación de la ubicación nueva |
| DSK-02.16 | met | `src-tauri/src/service/eventlog.rs` | Registro de eventos *Aplicación* |

## Manual steps

1. Instalar o desinstalar exige aceptar UAC; no se puede probar de forma automática. Tras un cambio aquí: instalar, ejecutar sin elevar `cargo test --test service_pipe_tests -- --ignored --nocapture`, desinstalar y comprobar que no queda la carpeta.
2. Los equipos con una versión anterior del protocolo deben desinstalar o reinstalar el servicio una vez desde Ajustes.

## Tests

`cargo test --manifest-path src-tauri/Cargo.toml --test service_pipe_tests --test engine_and_sync_tests` y `cargo test --manifest-path src-tauri/Cargo.toml --lib service`

## Common errors / traps

- Que el protocolo sea de solo lectura no protege la carpeta donde vive el binario ni lo que carga al arrancar.
- Compilar el servicio con las features por defecto vuelve a importar WebView2; usa `pnpm build:service`.
- `FILE_GENERIC_WRITE` incluye el derecho a crear instancias del pipe: por eso la máscara del cliente es explícita.
- Un `FlushFileBuffers` sobre el pipe espera al cliente sin límite; se usa `wait_peer_close` con plazo.
- `read_records` exige un USN que sea inicio de registro (`next_usn` de una consulta anterior); una posición arbitraria devuelve parámetro incorrecto.
- Con la app abierta como administrador no se usa el servicio: lee la MFT directamente.
- No pruebes permisos explotando la máquina: basta con `icacls`, `sc qc` y la lista de imports.

## Upstream candidates

- [x] `local-privilege-ipc`: carpeta compartida de datos, DLL importada junto al binario privilegiado, pipe exclusivo, cliente silencioso (promovido en 2.2.0)
- [ ] `local-privilege-ipc`: el derecho genérico de escritura en un pipe de Windows permite servir su nombre; incrustar el binario privilegiado evita copiarlo desde una carpeta del usuario (evidencia: `src-tauri/src/service/protocol.rs`, `src-tauri/build.rs`)
