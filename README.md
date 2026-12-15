<p align="center"><strong>Español</strong> &nbsp; | &nbsp; <a href="README.en.md">English</a></p>
<p align="center"><img src="assets/icon.png" width="84" alt="Traslado Codex"></p>
<h1 align="center">Traslado Codex</h1>
<p align="center">Lleva tus chats locales de Codex, ajustes y proyectos a otro PC con Windows.</p>
<p align="center"><a href="https://github.com/Tesyzov/traslado-codex/releases/tag/v3.1.0-beta.6">Descargar para Windows x64 · 3.1 beta 6</a> &nbsp; · &nbsp; <a href="GUIA.md">Guía paso a paso</a> &nbsp; · &nbsp; <a href="SECURITY.md">Seguridad</a></p>

![Elige entre crear una copia en el PC anterior y restaurarla en el PC nuevo](assets/home-es.png)

**Elige Español o English en la barra lateral.** La aplicación se abre en inglés si Windows está en inglés y en español en los demás casos. Puedes iniciarla en un idioma concreto con `--lang=es` o `--lang=en`.

> **Beta independiente.** Este proyecto no está afiliado a OpenAI. Usa formatos internos que pueden cambiar con cada versión de Codex. Conserva el equipo original y una segunda copia hasta comprobar tu trabajo.

## Primer traslado

1. **En el equipo anterior**, extrae el ZIP de Windows, abre `TrasladoCodex3.exe` y elige **Crear copia**. No necesitas instalar Python ni Rust.
2. En **Chats y carpetas**, revisa las ubicaciones de cada conversación. Marca los proyectos externos que necesites. Elegir una carpeta incluye los archivos ocultos y sus subcarpetas.
3. Cierra Codex y ChatGPT. Elige una ubicación fuera de las carpetas seleccionadas. Crea la copia y guarda la contraseña por separado.
4. **En el nuevo equipo**, instala una versión compatible de Codex, inicia sesión y cierra la aplicación. Selecciona **Restaurar copia**, verifica la copia y revisa los destinos.
5. Pulsa **Restaurar y analizar**. Comprueba los conflictos, abre los chats importantes y ejecuta los proyectos antes de retirar el equipo anterior.

## ¿Qué se guarda con cada chat?

El historial forma parte del perfil. Los archivos del proyecto pueden estar en otras carpetas. En este ejemplo se incluyó el proyecto, pero quedó fuera una carpeta de fotos. Todas las capturas usan datos ficticios.

![Vista previa de un chat fijado con las carpetas del PC anterior y sus destinos](assets/chats-es.png)

| Rutas del código | Dependencias |
| --- | --- |
| [![Comparación de una ruta original con su sustitución propuesta](assets/paths-es.png)](assets/paths-es.png) | [![Paquetes de Python pendientes en un proyecto](assets/packages-es.png)](assets/packages-es.png) |
| Compara las ubicaciones antes de modificar un archivo. | Revisa los paquetes y comandos antes de instalar. |

## Qué puedes revisar

| Vista | Qué hace |
| --- | --- |
| Copia de seguridad | Selección de carpetas, detección de proyectos y archivo cifrado con verificación de integridad. |
| Chats y carpetas | Vista del historial local con indicadores de fijados y referencias a trabajo, cambios, imágenes y resultados. |
| Restaurar | Conversión de rutas de usuario, destinos por proyecto y conservación del perfil anterior. |
| Rutas del código | Localiza rutas absolutas en texto. Ofrece reemplazos con confirmación y guarda originales. |
| Dependencias | Lee manifiestos y propone comandos de instalación para los gestores compatibles. |

Por ejemplo, puedes separar un proyecto de una carpeta compartida y trasladarlo de `C:\Sites\Demo` a `D:\Proyectos\Demo`. Primero se actualizan las referencias compatibles de Codex. Después puedes revisar las coincidencias dentro del código antes de editarlo.

## Compatibilidad y precauciones

- Windows x64 y perfil local estándar en `%USERPROFILE%\.codex`. La prueba de integración utiliza una base sintética compatible con las tablas de la familia `state_5.sqlite`. Una estructura distinta puede impedir la migración. No se admite una ubicación personalizada mediante CODEX_HOME.
- Se conserva el perfil anterior por separado. No se fusionan historiales. Los archivos de proyecto diferentes que ya existían permanecen en su sitio. La copia entrante queda en recuperación.
- La copia usa AES-256-GCM por bloques, derivación PBKDF2-HMAC-SHA256 y comprobación SHA-256 por archivo. No hay recuperación de la contraseña. El formato CMW2 es propio del proyecto y no cuenta con auditoría independiente.
- La aplicación no recupera contenidos ausentes del disco ni transfiere sesiones de navegador, licencias, servicios, permisos NTFS, entornos WSL o volúmenes Docker. La detección de dependencias es parcial.
- La exportación opcional de MySQL requiere AppServ en su ubicación predeterminada. La importación de SQL se deja en manos del usuario.
- Restaura solo respaldos propios. Los proyectos pueden contener programas, automatizaciones y secretos. Un gestor de paquetes puede ejecutar código de terceros. Revisa cada comando y trabaja sin permisos de administrador.
- **No publiques respaldos, perfiles, capturas con datos de chats ni informes.** Los datos extraídos y los informes de diagnóstico quedan sin cifrar. Consulta [SECURITY.md](SECURITY.md).

## Compilar y probar

Usa Rust estable para Windows MSVC x64 con Visual Studio Build Tools para C++ y el SDK de Windows. Desde PowerShell, en la raíz del repositorio, ejecuta lo siguiente.

```powershell
.\verify.ps1
```

El script comprueba el formato, ejecuta pruebas con datos sintéticos y genera el ejecutable de distribución. También puedes ejecutar los comandos directamente desde [verify.ps1](verify.ps1). Las bibliotecas de terceros se enumeran en [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).

## Licencia

[MIT](LICENSE) · [Contribuir](CONTRIBUTING.md) · [English](README.en.md)
