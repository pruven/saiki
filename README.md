# Saiki

![Saiki showing a typed word and two shortcuts](preview.png)

Saiki shows your keystrokes in a click-through overlay for demos and screen recordings on Wayland, Windows, and macOS. Rounded charcoal cards stack newest first along either screen edge and fade after the selected delay. Saiki renders them with [GPUI](https://gpui.rs/). The card style and motion take cues from [Hokum’s notifications](https://github.com/anomalyco/hokum).

The build pins a [published snapshot of Zed’s GPUI](https://github.com/gpui-archipelago/gpui-unofficial) for its Wayland layer-shell and click-through APIs.

## Install on Linux

Download `saiki-linux-x86_64.tar.gz` or `saiki-linux-aarch64.tar.gz` for your CPU from [Downloads](https://github.com/pruven/saiki/releases/latest). Extract the archive, open a terminal in the extracted folder, and run:

```sh
sh install.sh
```

This installs Saiki in `~/.local/bin` and adds its icon to your application launcher. Open **Saiki** from the launcher; the extracted download can then be deleted. No Rust toolchain or administrator access is needed to install the app. Quit Saiki before reinstalling or updating. To uninstall, quit Saiki and run `~/.local/bin/saiki-uninstall`; your settings are kept.

The Linux builds require glibc 2.39 or newer and the [Linux runtime dependencies](#linux-requirements). For older distributions, build from source.

## Install on Windows

Download `saiki-windows-x86_64-setup.exe` for Intel/AMD PCs or `saiki-windows-arm64-setup.exe` for ARM PCs from [Downloads](https://github.com/pruven/saiki/releases/latest). Open the setup file and follow the installation wizard. Then open **Saiki** from the Start menu. Setup installs for your account without administrator access, offers an optional desktop shortcut, and adds Saiki to **Settings → Apps** for uninstalling. To update, quit Saiki from the tray and run the newer setup file; your settings are kept. ZIP downloads remain available for portable use.

The x64 build requires Windows 10 version 1607 or newer; the ARM64 build requires Windows 11. Both require a Direct3D 11 capable GPU. Capture runs without administrator access. The overlay appears on the primary display and stays above ordinary application windows; exclusive fullscreen applications may cover it.

## Install on macOS

On an Apple silicon Mac running macOS 15 or later, download `saiki-macos-aarch64.zip` from [Downloads](https://github.com/pruven/saiki/releases/latest). Extract the ZIP and move **Saiki.app** to Applications. Release bundles use an ad-hoc signature and macOS may block a downloaded bundle. You can also build the app locally with the instructions below.

If macOS says it can’t verify Saiki and you trust the download, dismiss the alert, then go to **System Settings → Privacy & Security**. Click **Open Anyway** for Saiki and confirm the prompt. [Apple’s guide to opening downloaded apps](https://support.apple.com/en-us/102445)

Open Saiki and choose **Start capture**. Enable Saiki under **System Settings → Privacy & Security → Input Monitoring**, then reopen it and start capture again. Click Saiki in the Dock to reopen its controls or use the Saiki menu to start, pause, or quit. [Apple’s Input Monitoring guide](https://support.apple.com/en-bn/guide/mac-help/mchl4cedafb6/mac)

Shortcuts use **⌘ Command**, **⌥ Option**, **⌃ Control**, and **⇧ Shift**. Saiki also shows Fn/Globe, Caps Lock, editing and navigation keys, the numeric keypad, function keys, and dedicated keys for media, volume, brightness, keyboard backlight, Spotlight, Mission Control, Dictation, and Do Not Disturb when macOS delivers those events. The overlay appears on the primary display.

## Updates

Saiki checks GitHub for a stable release when you first open the controls. Use **Check for updates** to check again. When a newer release is available, **Release notes** opens the release notes. **Download update** opens the installer or installation package for your platform in your browser, preferring Windows setup over the portable ZIP. Follow the installation instructions above to apply a downloaded update.

## Run from source

On an Apple silicon Mac, install Rust 1.98 or later and Xcode with its Metal compiler, then run:

```sh
bin/build
open build/Saiki.app
```

Run `bin/test` for tests or `open -n build/Saiki.app --args --demo` for the preview. Settings are saved in `~/Library/Application Support/saiki`.

On Windows, install [Rust](https://www.rust-lang.org/tools/install) with the MSVC toolchain and Visual Studio Build Tools with **Desktop development with C++** and the Windows SDK. In PowerShell:

```powershell
.\bin\build.ps1
.\build\saiki.exe
```

For a native ARM64 build, select the ARM64 MSVC Rust toolchain and install the Visual Studio **MSVC ARM64/ARM64EC build tools** component along with the Windows SDK. On an ARM PC, run:

```powershell
rustup default stable-aarch64-pc-windows-msvc
.\bin\build.ps1 -Target aarch64-pc-windows-msvc
.\bin\test.ps1 -Target aarch64-pc-windows-msvc
```

To cross-compile from an x64 Windows PC, install the Visual Studio **MSVC ARM64/ARM64EC build tools** component and the Windows SDK, then run `rustup target add aarch64-pc-windows-msvc` and `.\bin\build.ps1 -Target aarch64-pc-windows-msvc`. Run the resulting executable and tests on an ARM PC. Both builds write `build\saiki.exe`. The build script also locates the SDK's x64 shader compiler for GPUI when it is not on PATH.

Use `.\bin\test.ps1` to run tests and `.\build\saiki.exe --demo` to preview the overlay. Settings are saved in `%APPDATA%\saiki`. The tray menu provides Open, Start, Pause, and Quit; launching Saiki again opens the existing session, and `.\build\saiki.exe --quit` exits it.

On Linux:

```sh
bin/build
build/saiki
```

Click **Start capture**, then close the controls or switch apps. Saiki stays in the tray and continues showing keys. Use the tray menu to open Saiki, start or pause capture, or quit. Launching Saiki again opens the current session, and `saiki --quit` exits it from the command line.

Enable the shortcuts-only option to hide ordinary typing. Pausing clears the cards. To include the overlay in a recording, capture an entire monitor.

Enable **Gamer Mode** to show each key press as its own card in a vertical stack, including Ctrl, Alt, Shift, Space, and Backspace. The stack also shows left, right, middle, and two side mouse buttons. Held inputs stay highlighted in place. Released inputs dim and fade using the overlay fade delay. The stack holds up to four keycaps and gives held keys priority. Switching between Gamer Mode and shortcuts-only clears the overlay.

Letters appear together as you type. Space finishes a word, Backspace edits the current word, and shortcuts get their own cards.

Open **Overlay position** and select **Drag overlay**. Drag the sample card to the desired spot, then select **Save profile**. You can also choose a preset or use the screen map. Select a saved profile to switch to it. To move it, choose a new point on the map and select **Update active profile**. Use **Fade delay** to choose how long cards stay visible after the last key, from 0.5 to 10 seconds. The default is 2.6 seconds. Saiki remembers both settings between launches.

On Linux and Windows, use **Super key display** to choose **Super** or **Windows icon**. The setting applies to standalone presses and shortcuts and is remembered between launches. Linux defaults to **Super** and Windows defaults to **Windows icon**.

Click **Preview** or run `build/saiki --demo` to show a sample stack.

| In the Saiki window | Action |
| --- | --- |
| Space | Start or pause capture |
| P | Open the position picker. Use arrows and Enter to select |
| [ / ] | Shorten or lengthen the fade delay |
| Q | Quit |
| ? | Show shortcuts |

Capture starts paused. Linux uses read-only access to the session’s keyboard devices, Windows uses a passive keyboard hook, and macOS uses a listen-only Quartz event tap. Cards stay in memory. Pause capture before typing sensitive text. Saiki pauses when the session locks or switches away. Start capture again after returning to the desktop.

## Linux requirements

- A Wayland compositor with `zwlr_layer_shell_v1`, such as Hyprland, Sway, or niri.
- A D-Bus session bus and a StatusNotifier-compatible tray for the tray icon.
- Read access to the session keyboard’s `/dev/input/event*` device. Saiki reports missing access in its window.
- A Vulkan driver, libinput, libudev, Wayland client libraries, xkbcommon, libxcb, Fontconfig, FreeType, system fonts, OpenSSL 3, and CA certificates. On Arch, see [PKGBUILD](pkgbuild/PKGBUILD) for package names. On Ubuntu 24.04, install the runtime libraries with:

  ```sh
  sudo apt install libvulkan1 libinput10 libudev1 libwayland-client0 libwayland-cursor0 \
    libxkbcommon0 libxkbcommon-x11-0 libxcb1 libfontconfig1 libfreetype6 \
    libssl3t64 ca-certificates xkb-data fonts-liberation
  ```

Saiki reads Hyprland’s main keyboard layout and active group when you start capture. On other compositors it uses xkbcommon’s defaults. Set `XKB_DEFAULT_LAYOUT`, `XKB_DEFAULT_VARIANT`, or `XKB_DEFAULT_OPTIONS` when launching Saiki to choose a layout explicitly. It shows physical keypresses and modifier chords. Text committed by IMEs and compose sequences is outside the overlay’s scope on either platform. Windows uses the foreground application’s keyboard layout.

## Package and test

Run `bin/install` to build and install the Arch package and launcher entry. Run `makepkg -f` inside `pkgbuild/` to build the package archive.

Run `bin/test` for keyboard layout, modifier, and stack ordering tests. Use `SAIKI_TEST_DEVICES=1 bin/test` from an active desktop session to test keyboard-device access.

To build a Windows installer locally, install Inno Setup 6, run `bin/build.ps1`, then `bin/package.ps1`. For an ARM64 binary, pass `-Arch arm64` to the packaging script. The setup file is written to `release/`.

To publish a release, match the versions in `Cargo.toml` and `Cargo.lock`, and push the matching `vX.Y.Z` tag. GitHub Actions builds and tests Linux and Windows on x64 and ARM64, and macOS on Apple silicon. It publishes Linux archives with install/uninstall scripts and launcher assets, Windows setup installers and portable ZIPs, and a macOS app ZIP with SHA-256 checksums. Running the workflow manually builds downloadable artifacts.
