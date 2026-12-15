# Traslado Codex

> Security review in progress. Do not use beta 1. This branch upgrades SQLite and reduces diagnostic output.

A community-built Windows x64 utility for moving local Codex conversations and project files to another PC. The desktop interface is in Spanish.

[Español](README.md) · [Security](SECURITY.md)

**Keep the original computer and a separate backup.** This independent project relies on internal Codex database tables. It is unaffiliated with OpenAI. Support for other schemas, custom CODEX_HOME locations, macOS and Linux is not established.

1. On the source PC, open **Chats y carpetas** to inspect the folders associated with each conversation. Select external project folders explicitly.
2. Close Codex and ChatGPT. Under **Copia de seguridad**, choose an output file outside the selected folders. Use a unique password and store it separately.
3. On the destination PC, install a compatible version of Codex. Sign in, close it, open **Restaurar** and verify your own archive. Check every destination before confirming.
4. Review conflicts and test your projects. Use **Rutas en código** to review path replacements and **Dependencias** to inspect package commands. Do not run commands from untrusted projects.

The old profile is set aside. Histories are not merged. Recovery folders and reports are private plaintext. Restoring can leave partial project files if interrupted. Keep the source untouched until you have validated the result.

Build on Windows with stable MSVC Rust, C++ Build Tools and the Windows SDK. Run the commands in [verify.ps1](verify.ps1). Tests construct synthetic profiles without reading real conversations.

[MIT license](LICENSE) · [Third-party notices](THIRD-PARTY-NOTICES.txt)
