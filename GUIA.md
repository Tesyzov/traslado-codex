# Guía de migración para Windows

Elige **Español** o **English** en la barra lateral. Para abrir siempre la aplicación en el idioma que prefieras, añade `--lang=es` o `--lang=en` al destino del acceso directo.

En **Inicio**, elige **Crear copia** en el PC anterior o **Restaurar copia** en el PC nuevo. En **Crear copia** hay tres pasos para elegir contenido, protegerlo con contraseña y revisar el resumen. En **Restaurar copia** puedes verificar el archivo sin escribir datos en el perfil. La sección **Guía y ayuda** está disponible desde el menú lateral.

## Antes de empezar

Usa la misma cuenta de ChatGPT y, si es posible, la misma versión de Codex en ambos equipos. Trabaja con el usuario de Windows al que pertenece el perfil. No abras la herramienta con otra cuenta de administrador.

El programa busca el perfil estándar en la carpeta de usuario. Si utilizas CODEX_HOME personalizado, esta versión no es adecuada. Guarda una copia independiente del equipo anterior. Si tu organización controla las exportaciones, comprueba primero qué información puedes trasladar.

## 1. Revisar el origen

**Crear copia** selecciona inicialmente el perfil local estándar y Documents/Codex cuando están disponibles. Revisa las otras filas. Marca manualmente los proyectos externos que quieras copiar. Cada carpeta marcada incluye normalmente todo su contenido, como archivos ocultos, código sin confirmar, archivos .env y repositorios Git. Desmarcar una subcarpeta no la excluye si seleccionas una carpeta superior.

En **Chats y carpetas**, elige una conversación. Las fijadas aparecen primero. El detalle distingue las carpetas seleccionadas, las que están fuera de la copia y las que no se encontraron. **Añadir carpeta completa** incluye todo su contenido. El historial se guarda con el perfil.

La aplicación muestra rutas encontradas en las bases locales, cuando están disponibles. Busca por título o identificador. Una referencia a una imagen, un comando o un archivo no demuestra que el proyecto lo necesite. Los elementos ausentes del disco no se pueden recuperar desde esta lista.

**Buscar proyectos** revisa indicadores en unidades fijas. Omite directorios del sistema, otros perfiles, ciertos entornos y enlaces. Usa **Añadir carpeta** para los directorios que falten.

**Analizar código y paquetes** ayuda a detectar referencias externas. Abre cada ubicación antes de agregarla. Una sola referencia puede apuntar a un directorio de gran tamaño o a datos sensibles. Puedes consultar el diagnóstico sin ejecutar las reparaciones.

## 2. Guardar y verificar

Cierra Codex y ChatGPT, incluidos los procesos en segundo plano. Detén las escrituras en los proyectos. Elige un archivo nuevo .cmw fuera de las carpetas marcadas. Utiliza NTFS o exFAT en una unidad con suficiente espacio. El archivo no se comprime. Conserva la contraseña por separado.

**Opciones avanzadas de servidor** solo aparece si se encuentra `mysqldump.exe` en `C:\AppServ\MySQL\bin`. Si utilizas AppServ, la opción de MySQL requiere su instalación en C:\AppServ y el servidor local en el puerto 3306. Incluye la configuración encontrada y solicita un volcado de las bases accesibles. Mantén MySQL encendido sin escrituras durante la exportación. Comprueba los permisos y las tablas no transaccionales. Revisa el SQL antes de importarlo en una instancia de prueba. No se restaura automáticamente sobre bases activas.

Espera a que termine la verificación. Si falla, no uses el archivo parcial. Cierra las aplicaciones que modifican archivos, revisa el espacio y vuelve a intentarlo con otro nombre.

## 3. Restaurar y comprobar

1. Entra en Codex una vez en el PC nuevo. Cierra Codex y ChatGPT.
2. Elige la copia, introduce la clave y pulsa **Verificar archivo**. Repite la clave para revisar los destinos.
3. Comprueba cada ruta antigua y nueva. Al cambiar el destino, elige la carpeta final exacta. Los destinos deben ser independientes. Para separar un proyecto de su carpeta superior utiliza **Separar proyecto**.
4. Comprueba que haya espacio para preparar toda la copia en el disco del perfil y espacio adicional en las demás unidades de destino.
5. Selecciona **Restaurar y analizar** y mantén el equipo encendido hasta terminar. El perfil nuevo conserva su identidad principal. Los perfiles no se fusionan.

La carpeta de recuperación se crea bajo el perfil del usuario con el prefijo Migracion-Codex-. Conserva su contenido en privado.

| Elemento | Uso |
| --- | --- |
| Codex-anterior | Perfil local que existía antes de restaurar. |
| Archivos | Preparación y copias entrantes que no reemplazaron los archivos existentes. Puede contener duplicados al cambiar de unidad. |
| Informe.json | Rutas en conflicto y recuentos de archivos, avisos y chats. |
| Rutas.json | Correspondencias que puedes volver a cargar para repetir el análisis. |
| Movimientos.jsonl | Registro de movimientos previstos. Si se interrumpe una operación, comprueba qué rutas existen. |
| Diagnostico.json | Resumen numérico por gestor, sin rutas ni contenido del código. |
| Servidor | Exportación opcional de AppServ. |

## Si se cierra el programa o se desconecta una unidad

**Durante la copia.** El programa usa un archivo temporal con un nombre aleatorio terminado en .parcial. Solo crea el nombre final .cmw después de volver a leer y comparar los datos del respaldo y los archivos de origen. Evita modificar el proyecto durante el proceso. Tras una interrupción, vuelve a conectar el disco y repite la exportación. Si ya existe un .cmw, verifícalo antes de decidir si necesitas otra copia. Un archivo temporal no es una copia finalizada.

**Durante la restauración.** Si es posible abre primero Traslado Codex, antes de iniciar Codex. Cierra Codex y ChatGPT por completo. Si se muestra el aviso de restauración interrumpida, pulsa **Comprobar y recuperar perfil**. El programa conserva los archivos completos de proyecto que ya llegaron a destino. No reemplaza archivos distintos ni vuelve a escribir el perfil si detecta una versión inesperada.

- Si todavía no se había cambiado el perfil, podrás repetir la restauración con el mismo archivo.
- Si el perfil activo falta y el anterior se guardó correctamente, el programa lo devuelve a su sitio. Repite la restauración después de revisar el mensaje.
- Si el nuevo perfil se activó y su huella de organización coincide, revisa el informe, los proyectos y el historial. Esa comprobación no ejecuta los programas.
- Si hay un perfil distinto o no se puede validar el estado, la recuperación se detiene. Conserva el directorio de recuperación y el archivo .traslado-codex-pendiente.json. No borres ni muevas esos datos para forzar la operación.

La recuperación no reanuda por bytes ni deshace todos los archivos de proyecto. Si falta espacio, usa una unidad con capacidad suficiente antes de reintentar. Al copiar entre unidades pueden quedar archivos temporales sin cifrar. Protege el disco y mantén una segunda copia independiente. Las pruebas simulan el cierre abrupto del proceso y no garantizan la recuperación ante averías físicas.

## 4. Corregir rutas

**Rutas del código** reconoce rutas absolutas de Windows en una selección de formatos de texto UTF-8 de hasta 4 MiB. No cubre todas las rutas calculadas en ejecución, variables, ubicaciones de red ni archivos binarios.

Elige una referencia y compara la ubicación escrita en el código con la propuesta. Comprueba la línea, el texto y el destino. La existencia de una carpeta no garantiza que sea la correcta. Puedes localizar un archivo o carpeta manualmente. Al confirmar se sustituye el mismo texto dentro del archivo, incluso en otras coincidencias. Prueba el resultado y revisa los cambios en Git.

Las copias previas se guardan en una carpeta Reparacion-Codex-. Consulta Cambios.jsonl para saber qué original corresponde a cada ruta. Para deshacer, guarda cualquier edición posterior, cierra la aplicación y copia el original a la ruta indicada.

## 5. Revisar paquetes y servicios

Abre **Dependencias**, elige un proyecto y revisa los paquetes pendientes. Despliega los comandos antes de seleccionar una instalación. Los indicadores locales son aproximaciones. Un paquete en otro entorno puede figurar como pendiente. El análisis no equivale a compilar ni iniciar el proyecto.

- Node.js y PHP pueden utilizar npm y Composer. Se omiten scripts de instalación y plugins de Composer. Esto puede requerir configuración posterior.
- Python busca manifiestos y metadatos locales. La acción de instalación requiere crear un entorno .venv nuevo. No se ejecuta el intérprete de un entorno existente. Si migraste un entorno entre máquinas, guárdalo aparte y vuelve a crearlo si es necesario.
- Rust admite cargo fetch. También hay acciones para Pub, Go y .NET. Gradle, Maven y Compose tienen análisis parcial.
- Si falta una herramienta compatible, puede proponerse WinGet. Comprueba la versión antes de aceptar. Reinicia el programa y repite el análisis tras instalar herramientas.

Revisa los comandos antes de confirmar. Pueden descargar dependencias y modificar el sistema. No existe una reversión automática de instalaciones.

## Recuperación y comprobación final

Abre Codex con la cuenta correcta. Comprueba conversaciones, fijados, orden y carpetas. Prueba cada programa y su conexión a servicios. Si necesitas volver al perfil anterior, cierra Codex y ChatGPT, renombra la carpeta .codex activa con un nombre libre y recupera Codex-anterior bajo el nombre .codex. Esto no revierte los proyectos ni las instalaciones.

No elimines el equipo original ni las copias de recuperación hasta completar la validación.
