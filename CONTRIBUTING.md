# Cómo contribuir

Gracias por ayudar a probar la migración. Reproduce los problemas con datos ficticios en una cuenta de prueba de Windows. Nunca adjuntes un perfil, una base SQLite, un respaldo ni un diagnóstico real.

1. Abre una incidencia con la versión de Windows, la versión del programa, los pasos mínimos y el resultado esperado. Elimina nombres, rutas y mensajes privados.
2. Para un cambio de código, crea una rama, añade una prueba de regresión y ejecuta verify.ps1.
3. Describe las diferencias de comportamiento, en especial si cambias el formato de copia, la selección de carpetas o los archivos que modifica el programa.

## Organización del código

- src/archive.rs gestiona el formato, la verificación y la recuperación.
- src/profile.rs lee y adapta el estado local de Codex.
- src/audit.rs y src/project.rs detectan rutas y dependencias.
- src/gui.rs contiene la interfaz gráfica.
- src/tests.rs usa un perfil temporal con una base sintética. Las pruebas deben seguir funcionando sin instalar Codex ni acceder a conversaciones reales.

Limita cada propuesta a un cambio comprobable. Si encuentras un problema de seguridad, sigue SECURITY.md.
