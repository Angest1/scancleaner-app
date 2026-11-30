# Gaming

Apartado de la app, no un modo. Tiene tres vistas: **Limpieza**, **Ajustes** e **Instalación fresca**. Los datos están en `src-tauri/src/gaming/catalog.json` y en `gamingRules` de `src-tauri/src/dev_cleaner/rules.json`.

## Qué hace y qué no

La app lee estados y abre la página nativa de Windows. No cambia ningún ajuste: el usuario lo hace en Windows.

- No aplica tweaks de registro ni desactiva servicios, telemetría, Copilot u otras funciones.
- No ejecuta scripts de terceros ni herramientas de «debloat».
- No toca el archivo de paginación.
- No instala drivers ni hace overclocking.
- No promete FPS.

Una prueba (`nothing_here_can_change_the_system`) revisa el código de `src-tauri/src/gaming/` y falla si aparece una API que escribe el registro, cambia servicios o activa características. Es una revisión del texto del código, no una garantía en ejecución.

## Cuándo se habilita algo

1. Un ítem sin fuente oficial no se carga habilitado: `GamingCatalog::validate` lo rechaza y hay una prueba.
2. Un acceso solo se ofrece en la familia de Windows donde se probó. Los builds menores que 22000 son Windows 10; el resto, Windows 11.
3. Lo no verificado lleva `enabled: false` y `TODO: verificar`.

**Todo se probó en Windows 10 Pro 22H2, build 19045.6466, el 2026-11-30. No había un equipo con Windows 11.** Por eso en Windows 11 las tarjetas y pasos se ven con su explicación y sus fuentes, pero sin botón de acceso y con «TODO: verificar». Para habilitarlos, prueba cada acceso allí y añade el build a `verificado.builds`.

## Limpieza

Las reglas usan el motor, los bloqueos, el plan de un uso, la Papelera y el registro que ya existían. Dos condiciones son comunes: sin juego en curso y sin el launcher abierto. Nada sale preseleccionado.

Aviso obligatorio de los cachés de shaders:

> Borrar estos cachés obliga a recompilar los shaders; los juegos pueden tener tirones la primera vez. Recomendado solo tras actualizar el driver de la GPU o ante problemas gráficos.

| Acceso | Cómo | Por qué así |
|---|---|---|
| Caché de shaders de DirectX | Liberador de espacio (`cleanmgr.exe`) | La especificación de DirectX dice que la caché se integra con él. La app solo mide la carpeta |
| Optimización de distribución | Liberador de espacio | Método nativo. El cmdlet pide elevación y no se verificó |
| Caché de descargas de Steam | Instrucciones para la opción de Steam | Es la única vía oficial. La app no la ejecuta |
| Juegos sin jugar | Lista de solo lectura; desinstalar desde Steam o Configuración | Nunca se borran carpetas de juegos. El umbral es 90 días y se puede cambiar |

La última partida se lee de `LastPlayed` en los manifiestos de Steam. Se comparó en este equipo con `localconfig.vdf` y coincidió con ±4 segundos. Al desinstalar se pueden perder partidas locales y mods.

### Juego en curso

`SHQueryUserNotificationState`: pantalla completa Direct3D, modo presentación u «ocupado». Si la llamada falla, se considera que no hay juego.

## Ajustes

| Tarjeta | Qué hace | Recomendación | Riesgo |
|---|---|---|---|
| Modo de juego | Mientras juegas, evita que Windows Update instale drivers y muestre avisos de reinicio, y ayuda a mantener una frecuencia más estable según el juego y el equipo. | recomendado | — |
| Frecuencia de la pantalla | Usa la frecuencia máxima que admite tu monitor a la resolución actual. | recomendado | — |
| Windows Update y drivers opcionales | Instala las actualizaciones pendientes y revisa las opcionales, donde Windows ofrece drivers. | recomendado | — |
| Driver de la GPU | Abre la página oficial del fabricante detectado. ScanCleaner no descarga ni instala drivers. | recomendado | — |
| Gráficos | Reúne las opciones de GPU de Windows. Cambia una cada vez y compara en tus juegos. | según hardware | — |
| Modo de energía | «Mejor rendimiento» prioriza la velocidad frente al consumo. | según uso | Más consumo, calor y ruido. En portátil, batería más corta. |
| Game Bar y capturas | Si no grabas, puedes apagar la grabación en segundo plano. Windows avisa en esa página de que puede afectar a la calidad del juego. | según uso | — |
| Aplicaciones de inicio | Desactiva lo que no necesites al iniciar sesión. Windows muestra el impacto de cada aplicación. | según uso | — |
| Xbox mode | Experiencia de juego a pantalla completa de Windows 11. | según hardware | — |
| BIOS/UEFI: XMP o EXPO y Resizable BAR | La memoria puede funcionar por debajo de su perfil si XMP o EXPO está apagado. Resizable BAR necesita GPU, placa y BIOS compatibles. | según hardware | XMP y EXPO son overclocking de memoria: si el equipo se vuelve inestable, vuelve al valor anterior. |
| Integridad de memoria | Impide que código malicioso entre en procesos protegidos. Microsoft indica que puede afectar al rendimiento en algunos equipos. | avanzado con riesgo | Desactivarla deja el equipo vulnerable. |
| Plataforma de máquina virtual (VMP) | Base de WSL2 y de otras herramientas de virtualización. | avanzado con riesgo | Desactivarla rompe lo que dependa de ella. |

Estados que se leen:

| Dato | Método | Si falla |
|---|---|---|
| GPU | DXGI | «Revisa en Configuración» |
| Frecuencia | `EnumDisplaySettingsExW`, misma resolución | Igual |
| Modo de energía | `PowerRegisterForEffectivePowerModeNotifications` | Igual |
| Integridad de memoria | WMI `Win32_DeviceGuard` | Igual |
| VMP | WMI `Win32_OptionalFeature` | Igual |

El resto no tiene una lectura documentada y muestra «Revisa en Configuración». Los estados se releen cuando la ventana recupera el foco.

El grupo «Avanzado (con riesgo)» empieza cerrado y pide confirmación antes de abrir nada. La tarjeta VMP lista en rojo lo que se detecta en el equipo: distribuciones WSL2, Docker Desktop y el emulador de Android.

## Instalación fresca

1. **Windows Update completo y drivers opcionales** (pide reinicio). Instala todo lo pendiente, revisa las opcionales y reinicia.
2. **Drivers de chipset** (pide reinicio). Instálalos desde la página del fabricante de tu placa o de la plataforma.
3. **Driver de la GPU** (pide reinicio). Usa la página oficial del fabricante detectado.
4. **BIOS: XMP o EXPO y Resizable BAR** (pide reinicio). Informativo. Sigue el manual de tu placa.
5. **Pantalla a frecuencia máxima y VRR**. Elige la frecuencia más alta y activa VRR si tu monitor la admite.
6. **Gráficos: GPU por app, HAGS y juegos en ventana** (pide reinicio). Cambia una opción cada vez. HAGS pide reiniciar.
7. **Modo de juego**. Comprueba que está activado.
8. **Modo de energía** (lo marca la app si lo detecta). «Mejor rendimiento» en escritorio; en portátil, solo enchufado.
9. **Game Bar y capturas**. Apaga la grabación en segundo plano si no la usas.
10. **Aplicaciones de inicio**. Deja solo lo que necesites al iniciar sesión.
11. **Xbox mode** (desactivado). Solo si tu equipo lo ofrece.
12. **Opcional: integridad de memoria y VMP** (pide reinicio, opcional). Solo si aceptas el riesgo. Lee las advertencias y los conflictos en «Avanzado» y reactívalas después.
13. **Prueba con tus juegos**. Compara antes y después con el overlay de tu GPU o de Game Bar. Si un cambio no mejora nada, deshazlo.

El progreso se guarda en `%APPDATA%\ScanCleaner\gaming.json`. Un paso con reinicio queda «Pendiente de reinicio» hasta que la hora de arranque de Windows es posterior a la marca. «Exportar a Markdown» guarda una copia en la carpeta que elijas.

## Integración con la limpieza programada y la bandeja

| Qué | Con un juego en curso | Detalle |
|---|---|---|
| Tarea programada | No trabaja, sale con código 6 y se reintenta cada 30 minutos, hasta 4 veces | [SCHEDULED_CLEANUP.md](SCHEDULED_CLEANUP.md#con-un-juego-en-curso) |
| Tarea elevada | Se pospone sin reintento | Igual |
| Bandeja | Pausa la reconciliación de prioridad media y baja, las alertas de espacio y las notificaciones que no son errores | [BACKGROUND_MODE.md](BACKGROUND_MODE.md#con-un-juego-en-curso) |
| «Ejecutar ahora» y limpieza rápida | Se ejecutan, pero las reglas gaming se omiten | Las pediste tú |

Reglas gaming en perfiles:

- Ninguna viene por defecto, ni en el perfil semanal ni en la limpieza rápida.
- Solo se ofrecen las habilitadas y probadas en tu familia de Windows. Hoy todas están desactivadas, así que no aparece ninguna.
- Las de nivel `revisar`, como los cachés de shaders, no se ejecutan hasta que las promueves una por una y con confirmación.
- Se resuelven como en este apartado y se omiten si hay un juego o su launcher está abierto.

Probado el 2026-11-30 en Windows 10 19045 con una tarea de prueba: `RestartOnFailure` no reintentó con código 6; una tarea de un solo uso que se vuelve a registrar mientras corre sí (tres ejecuciones seguidas). El ejecutable real, con una app a pantalla completa, salió con código 6, registró el reintento 1 y no registró más tras el cuarto. No se probó con un juego real, ni en Windows 11, ni la bandeja durante un juego.

## Contradicciones entre fuentes

| Tema | Contradicción | Decisión |
|---|---|---|
| Página a255f612 de Microsoft | El artículo redirige a la portada; su contenido solo se vio en el índice de búsqueda | No cuenta como fuente oficial suficiente. Se usa junto a otra |
| Emulador de Android y VMP | Su documentación habla de WHPX y no menciona VMP | Se advierte igualmente |
| `steam://uninstall` | La wiki lo describe de dos formas | No se usa |
| Integridad de memoria | Learn pide sesión elevada; en 19045 se leyó sin elevar | Se lee sin elevar; si falla, «desconocido» |
| HAGS y reinicio | El blog y Learn no mencionan el reinicio; la página de Learn sobre HAGS da 404 | Se recomienda reiniciar, lo conservador |
| `RestartOnFailure` | Learn: reintenta «if the task fails for any reason»; la prueba no lo confirma | Tarea de un solo uso |
| `cleanmgr` | Su página en Learn no lista estas dos opciones; otras páginas oficiales sí | Se abre la herramienta y elige el usuario |
| Caché de shaders de Intel | La ruta oficial aparece solo para un juego concreto | Desactivada |

## Desactivado o fuera

| Ítem | Motivo |
|---|---|
| `gaming-nvidia-shader-cache` | TODO: verificar en un equipo con GPU NVIDIA (DXCache, GLCache y LocalLow\NVIDIA\PerDriverVersion\DXCache). El artículo oficial no se pudo leer directamente (403) y pide apagar antes «Shader Cache Size» y reiniciar. |
| `gaming-intel-shader-cache` | TODO: verificar en un equipo con GPU Intel. El artículo oficial da la ruta solo para un juego concreto. |
| `gaming-steam-shader-cache` | TODO: verificar. No hay artículo oficial de Valve sobre el borrado manual de steamapps\shadercache; solo incidencias en su GitHub. Sin fuente oficial no se habilita. |
| `gaming-epic-webcache` | TODO: verificar en un equipo con el launcher de Epic Games instalado. |
| `ea-app` | TODO: verificar en un equipo con EA app instalada. |
| `ubisoft-connect` | TODO: verificar en un equipo con Ubisoft Connect. La carpeta está en Archivos de programa, que ScanCleaner protege. |
| `battle-net` | TODO: verificar en un equipo con Battle.net. La carpeta está en ProgramData. |
| `xbox-mode` | TODO: verificar. No hay forma documentada de detectar si está disponible; en Windows 10 la URI no abre ninguna página. |
| `xbox-mode` | TODO: verificar. Depende de la tarjeta Xbox mode. |

Fuera por falta de fuente o ruta oficial: caché de shaders de AMD, GOG Galaxy, `C:\NVIDIA`, `C:\AMD`, volcados y registros de Steam, frecuencia nominal de la RAM y el mito de los limpiadores de registro.

## URIs y herramientas probadas (19045.6466)

| Resultado | Accesos |
|---|---|
| Abren la página esperada | `ms-settings:` `gaming-gamemode`, `gaming-gamebar`, `gaming-gamedvr`, `display`, `display-advancedgraphics`, `powersleep`, `startupapps`, `windowsupdate`, `windowsupdate-optionalupdates`, `appsfeatures`, `delivery-optimization`, `storagesense`; `windowsdefender://coreisolation/`; `cleanmgr.exe`; `OptionalFeatures.exe` |
| No sirven aquí | `ms-settings:gaming-fullscreen` (no cambia de página), `ms-settings:display-advanced` (abre el ajuste de escala) |

En Windows 10, `display-advancedgraphics` solo muestra la preferencia de GPU por aplicación.

## Fuentes por ítem

### Reglas

| Ítem | Estado | Fuente | Tipo | Revisada | Build probado |
|---|---|---|---|---|---|
| `gaming-nvidia-shader-cache` | Desactivado | [NVIDIA Support: borrar la caché de shaders](https://nvidia.custhelp.com/app/answers/detail/a_id/5735) | Oficial (solo índice) | 2026-11-30 | — |
| `gaming-intel-shader-cache` | Desactivado | [Intel Support 000100668](https://www.intel.com/content/www/us/en/support/articles/000100668.html) | Oficial | 2026-11-30 | — |
| `gaming-steam-shader-cache` | Desactivado | [ValveSoftware/steam-for-linux, incidencia 7533](https://github.com/ValveSoftware/steam-for-linux/issues/7533) | Contraste | 2026-11-30 | — |
| `gaming-epic-webcache` | Desactivado | [Epic Games Support: vaciar la webcache del launcher](https://www.epicgames.com/help/c-202300000001636/a202300000013316) | Oficial (solo índice) | 2026-11-30 | — |

### Accesos de limpieza

| Ítem | Estado | Fuente | Tipo | Revisada | Build probado |
|---|---|---|---|---|---|
| `directx-shader-cache` | Habilitado | [DirectX-Specs: D3D12 Shader Cache](https://microsoft.github.io/DirectX-Specs/d3d/ShaderCache.html) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Microsoft Learn: D3D12_SHADER_CACHE_FLAGS](https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ne-d3d12-d3d12_shader_cache_flags) | Oficial | 2026-11-30 | 19045.6466 |
| `delivery-optimization` | Habilitado | [Microsoft Support: Optimización de distribución](https://support.microsoft.com/en-us/windows/deployment/updates-lifecycle/delivery-optimization-in-windows) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Microsoft Learn: preguntas frecuentes de Optimización de distribución](https://learn.microsoft.com/en-us/windows/deployment/do/waas-delivery-optimization-faq) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Microsoft Learn: Delete-DeliveryOptimizationCache](https://learn.microsoft.com/en-us/powershell/module/deliveryoptimization/delete-deliveryoptimizationcache) | Oficial | 2026-11-30 | 19045.6466 |
| `steam-descargas` | Habilitado | [Steam Support: vaciar la caché de descargas](https://help.steampowered.com/en/faqs/view/6AD7-820D-8BE5-E51F) | Oficial | 2026-11-30 | — |
| `juegos-sin-jugar` | Habilitado | [Microsoft Support: desinstalar aplicaciones y programas](https://support.microsoft.com/en-us/windows/uninstall-or-remove-apps-and-programs-in-windows-4b55f974-2cc6-2d2b-d092-5905080eaf98) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Steam Support: mover una instalación de Steam y sus juegos](https://help.steampowered.com/en/faqs/view/4BD4-4528-6B2E-8327) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Wiki de Valve: protocolo steam://](https://developer.valvesoftware.com/wiki/Steam_browser_protocol) | Contraste | 2026-11-30 | 19045.6466 |
| `ea-app` | Desactivado | [EA Help: borrar la caché](https://help.ea.com/en/articles/technical-issues/clear-cache/) | Oficial | 2026-11-30 | — |
| `ubisoft-connect` | Desactivado | [Ubisoft Support: vaciar la caché de Ubisoft Connect](https://www.ubisoft.com/en-us/help/connectivity-and-performance/article/emptying-the-cache-of-ubisoft-connect-pc/000061966) | Oficial | 2026-11-30 | — |
| `battle-net` | Desactivado | [Blizzard Support: borrar la caché de Battle.net](https://us.battle.net/support/en/article/34721) | Oficial | 2026-11-30 | — |

### Tarjetas

| Ítem | Estado | Fuente | Tipo | Revisada | Build probado |
|---|---|---|---|---|---|
| `modo-juego` | Habilitado | [Xbox Support: usar el Modo de juego en Windows](https://support.xbox.com/en-US/help/games-apps/game-setup-and-play/use-game-mode-gaming-on-pc) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Microsoft Learn: iniciar la Configuración de Windows](https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-settings) | Oficial | 2026-11-30 | 19045.6466 |
| `pantalla` | Habilitado | [Microsoft Support: cambiar la frecuencia de actualización](https://support.microsoft.com/en-us/windows/hardware/display-graphics/change-the-refresh-rate-on-your-monitor-in-windows) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Microsoft Learn: EnumDisplaySettingsExW](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-enumdisplaysettingsexw) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Microsoft Learn: iniciar la Configuración de Windows](https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-settings) | Oficial | 2026-11-30 | 19045.6466 |
| `windows-update` | Habilitado | [Microsoft Support: obtener drivers recomendados y actualizados](https://support.microsoft.com/en-us/windows/hardware/drivers/automatically-get-recommended-and-updated-hardware-drivers) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Microsoft Learn: iniciar la Configuración de Windows](https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-settings) | Oficial | 2026-11-30 | 19045.6466 |
| `driver-gpu` | Habilitado | [NVIDIA: descarga de drivers](https://www.nvidia.com/en-us/drivers/) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [NVIDIA App](https://www.nvidia.com/en-us/software/nvidia-app/) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [AMD: drivers y soporte](https://www.amd.com/en/support/download/drivers.html) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Intel: Driver & Support Assistant](https://www.intel.com/content/www/us/en/support/detect.html) | Oficial | 2026-11-30 | 19045.6466 |
| `graficos` | Habilitado | [Blog de DirectX: programación de GPU acelerada por hardware](https://devblogs.microsoft.com/directx/hardware-accelerated-gpu-scheduling/) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Blog de DirectX: novedades en gráficos y juegos](https://devblogs.microsoft.com/directx/updates-in-graphics-and-gaming/) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Blog de DirectX: la página de Gráficos rediseñada](https://devblogs.microsoft.com/directx/navigating-the-redesigned-graphics-settings-page) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Microsoft Support: optimizaciones para juegos en ventana (Windows 11)](https://support.microsoft.com/en-us/windows/optimizations-for-windowed-games-in-windows-11-3f006843-2c7e-4ed0-9a5e-f9389e535952) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Microsoft Support: configuración de HDR en Windows](https://support.microsoft.com/en-us/windows/hdr-settings-in-windows-2d767185-38ec-7fdc-6f97-bbc6c5ef24e6) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Microsoft Learn: iniciar la Configuración de Windows](https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-settings) | Oficial | 2026-11-30 | 19045.6466 |
| `modo-energia` | Habilitado | [Microsoft Support: cambiar el modo de energía](https://support.microsoft.com/kb/4026458) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Microsoft Learn: PowerRegisterForEffectivePowerModeNotifications](https://learn.microsoft.com/en-us/windows/win32/api/powersetting/nf-powersetting-powerregisterforeffectivepowermodenotifications) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Microsoft Learn: iniciar la Configuración de Windows](https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-settings) | Oficial | 2026-11-30 | 19045.6466 |
| `game-bar` | Habilitado | [Xbox Support: conocer Game Bar en Windows](https://support.xbox.com/en-US/help/games-apps/game-setup-and-play/get-to-know-game-bar-on-windows-10) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Microsoft Learn: iniciar la Configuración de Windows](https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-settings) | Oficial | 2026-11-30 | 19045.6466 |
| `apps-inicio` | Habilitado | [Microsoft Support: configurar aplicaciones de inicio](https://support.microsoft.com/en-us/windows/configure-startup-applications-in-windows-115a420a-0bff-4a6f-90e0-1934c844e473) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Microsoft Learn: iniciar la Configuración de Windows](https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-settings) | Oficial | 2026-11-30 | 19045.6466 |
| `xbox-mode` | Desactivado | [Windows Experience Blog: Xbox mode (2026-04-30)](https://blogs.windows.com/windowsexperience/2026/04/30/windows-11-pc-gamers-xbox-mode-rolls-out-and-rog-xbox-ally-updates-include-auto-sr-preview/) | Oficial | 2026-11-30 | — |
|  |  | [Microsoft Support: experiencia de juego a pantalla completa](https://support.microsoft.com/en-us/topic/windows-gaming-full-screen-experience-67fb8d12-5467-4a95-8adf-0a10789576ab) | Oficial | 2026-11-30 | — |
|  |  | [Microsoft Learn: iniciar la Configuración de Windows](https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-settings) | Oficial | 2026-11-30 | — |
| `bios` | Habilitado | [Intel: Extreme Memory Profile (XMP)](https://www.intel.com/content/www/us/en/gaming/extreme-memory-profile-xmp.html) | Oficial | 2026-11-30 | — |
|  |  | [AMD: tecnología EXPO](https://www.amd.com/en/products/processors/technologies/expo.html) | Oficial | 2026-11-30 | — |
|  |  | [Intel Support: Resizable BAR](https://www.intel.com/content/www/us/en/support/articles/000090831/graphics.html) | Oficial | 2026-11-30 | — |
|  |  | [NVIDIA: Resizable BAR](https://www.nvidia.com/en-us/geforce/news/geforce-rtx-30-series-resizable-bar-support/) | Oficial | 2026-11-30 | — |
| `integridad-memoria` | Habilitado | [Microsoft Support: Aislamiento del núcleo](https://support.microsoft.com/windows/core-isolation-e30ed737-17d8-42f3-a2a9-87521df09b78) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Microsoft Learn: integridad de memoria y Win32_DeviceGuard](https://learn.microsoft.com/en-us/windows/security/hardware-security/enable-virtualization-based-protection-of-code-integrity) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Microsoft Support: opciones para optimizar el rendimiento en juegos](https://support.microsoft.com/en-us/topic/a255f612-2949-4373-a566-ff6f3f474613) | Oficial (solo índice) | 2026-11-30 | 19045.6466 |
|  |  | [gHacks: Microsoft explica qué desactivar para jugar](https://www.ghacks.net/2022/10/07/microsoft-turn-off-security-features-to-improve-windows-11-gaming-performance/) | Contraste | 2026-11-30 | 19045.6466 |
| `vmp` | Habilitado | [Microsoft Learn: preguntas frecuentes de WSL](https://learn.microsoft.com/en-us/windows/wsl/faq) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Docker Docs: instalar en Windows](https://docs.docker.com/desktop/setup/install/windows-install/) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Android Developers: aceleración del emulador](https://developer.android.com/studio/run/emulator-acceleration) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Microsoft Learn: Win32_OptionalFeature](https://learn.microsoft.com/en-us/windows/win32/cimwin32prov/win32-optionalfeature) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Microsoft Learn: comandos básicos de WSL](https://learn.microsoft.com/en-us/windows/wsl/basic-commands) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Microsoft Support: opciones para optimizar el rendimiento en juegos](https://support.microsoft.com/en-us/topic/a255f612-2949-4373-a566-ff6f3f474613) | Oficial (solo índice) | 2026-11-30 | 19045.6466 |
|  |  | [gHacks: Microsoft explica qué desactivar para jugar](https://www.ghacks.net/2022/10/07/microsoft-turn-off-security-features-to-improve-windows-11-gaming-performance/) | Contraste | 2026-11-30 | 19045.6466 |

### Pasos del checklist

| Ítem | Estado | Fuente | Tipo | Revisada | Build probado |
|---|---|---|---|---|---|
| `windows-update` | Habilitado | [Microsoft Support: obtener drivers recomendados y actualizados](https://support.microsoft.com/en-us/windows/hardware/drivers/automatically-get-recommended-and-updated-hardware-drivers) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Microsoft Learn: GetTickCount64](https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/nf-sysinfoapi-gettickcount64) | Oficial | 2026-11-30 | 19045.6466 |
| `chipset` | Habilitado | [AMD: instalar los drivers de chipset Ryzen](https://www.amd.com/en/resources/support-articles/faqs/CHIPSET-INSTALL.html) | Oficial | 2026-11-30 | — |
|  |  | [Intel: Driver & Support Assistant](https://www.intel.com/content/www/us/en/support/detect.html) | Oficial | 2026-11-30 | — |
| `driver-gpu` | Habilitado | [NVIDIA: descarga de drivers](https://www.nvidia.com/en-us/drivers/) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [AMD: drivers y soporte](https://www.amd.com/en/support/download/drivers.html) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Intel: Driver & Support Assistant](https://www.intel.com/content/www/us/en/support/detect.html) | Oficial | 2026-11-30 | 19045.6466 |
| `bios` | Habilitado | [Intel: Extreme Memory Profile (XMP)](https://www.intel.com/content/www/us/en/gaming/extreme-memory-profile-xmp.html) | Oficial | 2026-11-30 | — |
|  |  | [AMD: tecnología EXPO](https://www.amd.com/en/products/processors/technologies/expo.html) | Oficial | 2026-11-30 | — |
|  |  | [Intel Support: Resizable BAR](https://www.intel.com/content/www/us/en/support/articles/000090831/graphics.html) | Oficial | 2026-11-30 | — |
| `pantalla` | Habilitado | [Microsoft Support: cambiar la frecuencia de actualización](https://support.microsoft.com/en-us/windows/hardware/display-graphics/change-the-refresh-rate-on-your-monitor-in-windows) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Blog de DirectX: la página de Gráficos rediseñada](https://devblogs.microsoft.com/directx/navigating-the-redesigned-graphics-settings-page) | Oficial | 2026-11-30 | 19045.6466 |
| `graficos` | Habilitado | [Blog de DirectX: programación de GPU acelerada por hardware](https://devblogs.microsoft.com/directx/hardware-accelerated-gpu-scheduling/) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Blog de DirectX: la página de Gráficos rediseñada](https://devblogs.microsoft.com/directx/navigating-the-redesigned-graphics-settings-page) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Microsoft Support: optimizaciones para juegos en ventana (Windows 11)](https://support.microsoft.com/en-us/windows/optimizations-for-windowed-games-in-windows-11-3f006843-2c7e-4ed0-9a5e-f9389e535952) | Oficial | 2026-11-30 | 19045.6466 |
| `modo-juego` | Habilitado | [Xbox Support: usar el Modo de juego en Windows](https://support.xbox.com/en-US/help/games-apps/game-setup-and-play/use-game-mode-gaming-on-pc) | Oficial | 2026-11-30 | 19045.6466 |
| `modo-energia` | Habilitado | [Microsoft Support: cambiar el modo de energía](https://support.microsoft.com/kb/4026458) | Oficial | 2026-11-30 | 19045.6466 |
| `game-bar` | Habilitado | [Xbox Support: conocer Game Bar en Windows](https://support.xbox.com/en-US/help/games-apps/game-setup-and-play/get-to-know-game-bar-on-windows-10) | Oficial | 2026-11-30 | 19045.6466 |
|  |  | [Microsoft Learn: iniciar la Configuración de Windows](https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-settings) | Oficial | 2026-11-30 | 19045.6466 |
| `apps-inicio` | Habilitado | [Microsoft Support: configurar aplicaciones de inicio](https://support.microsoft.com/en-us/windows/configure-startup-applications-in-windows-115a420a-0bff-4a6f-90e0-1934c844e473) | Oficial | 2026-11-30 | 19045.6466 |
| `xbox-mode` | Desactivado | [Microsoft Support: experiencia de juego a pantalla completa](https://support.microsoft.com/en-us/topic/windows-gaming-full-screen-experience-67fb8d12-5467-4a95-8adf-0a10789576ab) | Oficial | 2026-11-30 | — |
| `avanzado` | Habilitado | [Microsoft Support: Aislamiento del núcleo](https://support.microsoft.com/windows/core-isolation-e30ed737-17d8-42f3-a2a9-87521df09b78) | Oficial | 2026-11-30 | — |
|  |  | [Microsoft Learn: preguntas frecuentes de WSL](https://learn.microsoft.com/en-us/windows/wsl/faq) | Oficial | 2026-11-30 | — |
|  |  | [Microsoft Support: opciones para optimizar el rendimiento en juegos](https://support.microsoft.com/en-us/topic/a255f612-2949-4373-a566-ff6f3f474613) | Oficial (solo índice) | 2026-11-30 | — |
| `prueba` | Habilitado | [Xbox Support: conocer Game Bar en Windows](https://support.xbox.com/en-US/help/games-apps/game-setup-and-play/get-to-know-game-bar-on-windows-10) | Oficial | 2026-11-30 | — |
|  |  | [NVIDIA App](https://www.nvidia.com/en-us/software/nvidia-app/) | Oficial | 2026-11-30 | — |

### Mitos

| Ítem | Estado | Fuente | Tipo | Revisada | Build probado |
|---|---|---|---|---|---|
| `bcdedit` | Habilitado | [Microsoft Learn: BCDEdit /set](https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/bcdedit--set) | Oficial | 2026-11-30 | — |
| `paginacion` | Habilitado | [Microsoft Learn: introducción a los archivos de paginación](https://learn.microsoft.com/en-us/troubleshoot/windows-client/performance/introduction-to-the-page-file) | Oficial | 2026-11-30 | — |


## Cómo actualizar

1. Abre las fuentes del ítem y comprueba que siguen diciendo lo mismo.
2. Prueba el acceso y la lectura en cada versión de Windows que quieras habilitar.
3. Cambia `verificado.fecha` y añade el build a `verificado.builds`.
4. Para quitar un `TODO: verificar`, borra `todo` y pon `enabled: true`. Sin fuente oficial, la carga falla.
5. Ejecuta `cargo test --lib gaming` y `pnpm test`. Actualiza las tablas de este documento.
