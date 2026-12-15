<p align="center"><a href="README.md">Español</a> &nbsp; | &nbsp; <strong>English</strong></p>
<p align="center"><img src="assets/icon.png" width="84" alt="Traslado Codex"></p>
<h1 align="center">Traslado Codex</h1>
<p align="center">Move your local Codex chats, settings and projects to another Windows PC.</p>
<p align="center"><a href="https://github.com/Tesyzov/traslado-codex/releases/tag/v3.1.0-beta.7">Download for Windows x64 · 3.1 beta 7</a> &nbsp; · &nbsp; <a href="#first-migration">Quick start</a> &nbsp; · &nbsp; <a href="SECURITY.md">Security</a></p>

![Choose between creating a backup on your old PC and restoring it on your new PC](assets/home-en.png)

**Select English or Español in the sidebar.** The app starts in English on English-language Windows systems and Spanish otherwise. To start in a specific language, use `--lang=en` or `--lang=es`.

> This independent beta is unaffiliated with OpenAI. Codex uses internal data formats that may change. Keep your old computer and a separate backup until you have verified your work.

## First migration

1. **On your old PC**, extract the Windows ZIP and open `TrasladoCodex3.exe`. You do not need Python or Rust. Choose **Create backup**.
2. Use **Chats and folders** to check the locations associated with each conversation. Select external projects explicitly. Selected folders include hidden files and their subfolders.
3. Close Codex and ChatGPT. Choose a new file outside the selected folders, preferably on an external drive. Store the backup password separately.
4. **On your new PC**, install a compatible version of Codex, sign in and close it. Choose **Restore backup**. Verify your file and review each destination.
5. Choose **Restore and scan**. Check conflicts, open important chats and run your projects before retiring the old PC.

## What travels with a chat?

Chat history belongs to your profile. Project files can live elsewhere. This example shows a project included in the backup and a separate photos folder that was left out. All screenshots use fictional data.

![Backup preview showing a pinned conversation and its original and destination folders](assets/chats-en.png)

| Code paths | Dependencies |
| --- | --- |
| [![Compare the path in a file with its proposed replacement](assets/paths-en.png)](assets/paths-en.png) | [![Review pending Python packages for one project](assets/packages-en.png)](assets/packages-en.png) |
| Compare old paths with proposed replacements. Review the file and line before confirming. The app saves originals before editing. | Inspect project manifests and review proposed installation commands. You decide which projects to install packages for. |

## Compatibility and precautions

- Windows x64 with the standard `%USERPROFILE%\.codex` profile. Integration tests use a synthetic database compatible with the `state_5.sqlite` family. Other schemas may prevent migration. Custom `CODEX_HOME` locations are unsupported.
- Your previous profile is set aside. Histories are not merged. Existing conflicting project files stay in place and incoming copies go to recovery.
- Backups use AES-256-GCM blocks, PBKDF2-HMAC-SHA256 and per-file SHA-256 checks. There is no password recovery. The custom CMW2 format has not been independently audited.
- Missing files, browser sessions, licenses, services, NTFS permissions, WSL environments and Docker volumes are outside the migration. Dependency detection is partial.
- Optional MySQL export requires AppServ in its standard location. Import SQL manually after reviewing it.
- Restore only your own backups. Projects can contain secrets and automation. Package managers may execute third-party code. Review commands and avoid administrator privileges.
- **Keep backups, profiles, chat screenshots and reports private.** Extracted data and reports are unencrypted. See [SECURITY.md](SECURITY.md).
- If a backup stops, keep the originals and use a new file name. If a restore stops, close Codex and ChatGPT, reopen Traslado Codex and follow the recovery prompts. Check project files before retrying.

## Build and test

Install stable Rust for Windows MSVC x64, Visual Studio C++ Build Tools and the Windows SDK. Run this command from the repository root in PowerShell.

```powershell
.\verify.ps1
```

The [verification script](verify.ps1) checks formatting, runs Clippy and synthetic tests, and builds the Windows executable. See [third-party notices](THIRD-PARTY-NOTICES.txt) for dependencies.

[MIT license](LICENSE) · [Contributing](CONTRIBUTING.md) · [Español](README.md)
