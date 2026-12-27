# Getting the game data

You need the **Windows version** of *Sid Meier's Railroads!*. railroads-re only reads its files and never changes them.

| Version | Does it work? |
|---|---|
| Disc | Works, with or without patch 1.1. Install the game first. |
| [Steam](https://store.steampowered.com/app/7600/) | Works on Windows. |
| [GOG](https://www.gog.com/game/sid_meiers_railroads) | Not tested. If you try it, please [open an issue](../../../issues) and say how it went. |
| Mac version (Feral Interactive) | Not tested. Use the [Windows files](#macos) instead. |
| iPhone, iPad, Android | Does not work. |

## First start

The downloads are not signed, so your system shows a warning the first time:

- **Windows** shows "Windows protected your PC". Click *More info*, then *Run anyway*.
- **macOS** says it cannot check the app. Close that window, open *System Settings*, *Privacy & Security*, and click
  *Open Anyway*. If macOS then asks whether railroads-re can read a folder, allow it.

If railroads-re can't find the original game, click **Choose folder...** and select the folder that contains `Assets` and
`Resource`, for example `C:\Program Files (x86)\Steam\steamapps\common\Sid Meier's Railroads`.

You can also set the folder with `--game-dir <folder>` or the environment variable `SMR_GAME_DIR`.

## macOS

Steam on a Mac installs the Mac version. You can get the Windows files in one of these ways:

- **A PC.** Install the game on a Windows computer and copy the whole game folder.
- **GOG.** Download the offline installer and unpack it with [innoextract](https://constexpr.org/innoextract/):

  ```sh
  brew install innoextract
  innoextract --gog --output-dir ~/Games/Railroads setup_sid_meiers_railroads*.exe
  ```

- **Steam.** If you own the game, SteamCMD can download the Windows files. Replace `YOUR_STEAM_NAME` with your Steam
  name. SteamCMD then asks for your password:

  ```sh
  brew install --cask steamcmd
  steamcmd +@sSteamCmdForcePlatformType windows +force_install_dir ~/Games/Railroads \
           +login YOUR_STEAM_NAME +app_update 7600 validate +quit
  ```

Then click **Choose folder...** in railroads-re and select that folder.

## If something does not work

- **"This is not the folder of the game."** Select the folder that contains `Assets` and `Resource`. To find it in
  Steam, right-click the game and choose *Manage*, *Browse local files*.
- **"The game in this folder is not complete."** In Steam use *Verify integrity of game files*, in GOG Galaxy
  *Verify / Repair*. For the disc version, install the game again.
- **"This is the installer, not the installed game."** On Windows, run the installer first. On a Mac, unpack it
  with innoextract.
