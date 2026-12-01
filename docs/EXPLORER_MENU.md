# Integración con el Explorador

«Analizar con ScanCleaner» en el menú de carpetas, unidades y fondo de una carpeta abierta. Abre la carpeta en el treemap; no limpia ni eleva nada.

## Menú clásico (implementado)

- Claves por usuario, sin administrador: `HKCU\Software\Classes\{Directory,Drive,Directory\Background}\shell\ScanCleaner` y su `command`. El código está en `src-tauri/src/background/explorer_menu.rs`; borra solo esas claves, una a una y sin recursión.
- Comando: `"<exe>" --explore "%V"`. Una unidad llega como `"C:\"`, donde `\"` es una comilla: `startup::folder_argument` la repone. Solo se aceptan rutas `X:\...` (sin red, dispositivos, `..` ni flujos) de hasta 1900 bytes; con una más larga la app se abre sin ir a ella.
- Con la app abierta, la ruta va por el pipe entre instancias (`open_folder`) y se vuelve a validar. Una app elevada no sirve ese pipe: solo muestra su ventana.
- Ajuste `explorerMenu` en `settings.json`: `null` (sin decidir), `true` o `false`. El instalador (`--install-explorer-menu`) lo activa salvo que sea `false`; el desinstalador (`--remove-explorer-menu`) quita las entradas de su copia. El portable no lo activa por sí solo.
- Al arrancar, si está activo y las entradas apuntan a otra ruta, pasan a la copia que arranca; si alguien las borró, no se recrean.

## Menú moderno de Windows 11 (no implementado)

El primer nivel del menú no lee `shell\...\command`. Requiere:

1. Un servidor COM con `IExplorerCommand` (una DLL, normalmente en `dllhost` mediante `com:SurrogateServer`).
2. Identidad de paquete: MSIX, o un paquete disperso (*packaging with external location*, Windows 10 2004 o posterior) que declare `desktop4:FileExplorerContextMenus` con `desktop5:ItemType` `Directory` y `Directory\Background`.
3. Un paquete firmado por un certificado en el que confíe el equipo, registrado al instalar (`PackageManager.AddPackageByUriAsync` con `ExternalLocationUri`) y retirado al desinstalar.

No es viable con el empaquetado actual: NSIS por usuario y portable, sin firma y sin identidad de paquete. Queda como mejora futura, después de la firma de código. Referencia: Microsoft Learn, «Integrate your desktop app with Windows using packaging extensions» y «Grant package identity by packaging with external location».

- TODO: verificar si el menú moderno admite unidades (`Drive`) además de carpetas.
- TODO: verificar en Windows 10 y 11 reales los tres menús, el instalador y el desinstalador; con rutas de más de 260 caracteres, además, qué entrega el Explorador en `%V`.
