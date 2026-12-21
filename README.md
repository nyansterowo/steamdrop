<img src="https://zuppy.naekiz.com/raw/BBJ5yUeg" alt="SteamDrop" width="140" align="right">

<b>SteamDrop</b> - Send files to your friends directly over the Steam network. No cloud, no links, no size limits.

Files travel through Steam's relay network (Steam Datagram Relay). That's why SteamDrop works where regular file sharing services are slow or blocked: if your friend's Steam works, the file will get through.

## <picture><source media="(prefers-color-scheme: dark)" srcset="https://api.iconify.design/lucide/hammer.svg?color=white"><img src="https://api.iconify.design/lucide/hammer.svg?color=black" width="20" height="20"></picture> Building from source

You need [Node.js](https://nodejs.org) 20+, [Rust](https://rustup.rs) and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```powershell
npm install
npm run tauri dev
```

Build a release:

```powershell
npm run release
```

The `release` folder will contain the `SteamDrop-setup.exe` installer and the `SteamDrop-portable.zip` archive.

Stack: [Tauri 2](https://tauri.app), [Svelte 5](https://svelte.dev), [Tailwind CSS 4](https://tailwindcss.com), [steamworks-rs](https://github.com/Noxime/steamworks-rs).

## <picture><source media="(prefers-color-scheme: dark)" srcset="https://api.iconify.design/lucide/download.svg?color=white"><img src="https://api.iconify.design/lucide/download.svg?color=black" width="20" height="20"></picture> Installation

**[Download installer](https://github.com/nyansterowo/steamdrop/releases/latest/download/SteamDrop-setup.exe)** · [Portable version](https://github.com/nyansterowo/steamdrop/releases/latest/download/SteamDrop-portable.zip), [All releases](https://github.com/nyansterowo/steamdrop/releases)

1. Download the installer from the link above, it's always the latest version.
2. Run it. No admin rights needed, the app is installed for the current user only.
3. Launch SteamDrop from the Start menu.

If you don't want to install anything, grab the portable version: unzip it to any folder and run `SteamDrop.exe`. Keep `SteamDrop.exe` and `steam_api64.dll` in the same folder.

## <picture><source media="(prefers-color-scheme: dark)" srcset="https://api.iconify.design/lucide/sparkles.svg?color=white"><img src="https://api.iconify.design/lucide/sparkles.svg?color=black" width="20" height="20"></picture> Features

- **Your Steam friends, right away:** No sign-up, no setup.
- **See who can receive:** Friends with SteamDrop open are shown at the top of the list.
- **Files of any size:** Send several at once.
- **Resume:** If the connection drops, the transfer continues where it stopped.
- **Runs in the background:** Lives in the tray and starts with Windows.

## <picture><source media="(prefers-color-scheme: dark)" srcset="https://api.iconify.design/lucide/mouse-pointer-click.svg?color=white"><img src="https://api.iconify.design/lucide/mouse-pointer-click.svg?color=black" width="20" height="20"></picture> How to use

**Send:** pick a friend from the list, add files and click **Send**.

**Receive:** when a friend sends you a file, a notification pops up. Click **Accept**. Files are saved to your Downloads folder, you can change it in the settings.

---

<sub>P.S. made this for my fellow Turkmen bros, who have the whole internet banned, so sending them anything at all turns into a whole quest ¯\\\_(ツ)\_/¯</sub>
