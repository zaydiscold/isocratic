# The desktop app

`apps/desktop` shows the page in a window of the system: files, saving, printing, keys, menus. It
replaces the Rust shell of 1.0.0 (489 lines on Tauri). It is Blood on all three systems. The engine is
in the page, as WebAssembly, as it was before: the Rust shell ran no engine of its own either.

## Parts

| File | What it does |
|---|---|
| `src/shell.blood` | Decides. Takes the page's messages, answers with acts. The same on every system |
| `src/door.blood` | The private socket for agents, with its limits |
| `src/page.blood` | Which files the page may load, and its rules |
| `src/bridge.blood` | The script that joins page and shell, 59 lines of JavaScript |
| `src/mac`, `src/linux`, `src/win` | One window each. They carry the acts out |
| `test/trial-main.txt` | A `main` for tests, which can run scripts in the page. Never in the app |

No Objective-C, no C. The system's libraries are called from Blood by name, and callbacks are Blood
functions. Not Blood: the 59 lines of JavaScript, the packing scripts in `pack/`, and on Windows
Microsoft's `WebView2Loader.dll` (160,320 bytes; 1.0.0 had the same code linked in).

## Building

From the top of the tree. `PAGE` is the folder `apps/web` builds, with `index.html` and the engine.
Any page of that shape can take its place.

    apps/desktop/pack/mac.sh PAGE OUT
    apps/desktop/pack/linux.sh PAGE OUT x64
    apps/desktop/pack/windows.sh PAGE OUT WebView2Loader.dll
    TRIAL=1 NO_DMG=1 apps/desktop/pack/mac.sh PAGE OUT an.identifier.of.its.own "Isocratic Trial"

`pack/page.sh` changes the page's own rules so that it fetches the engine from beside itself and not
from the public site. `pack/windows.nsi` makes the installer where `makensis` is at hand.

## What it does, against 1.0.0

Tried: M on a Mac (macOS 27, Apple chip), L on Linux (Debian 13, arm64, WebKitGTK, virtual screen).
On 25 December 2026 the packed apps were also installed, opened, used and removed again by a script on
Windows Server 2025 and on Ubuntu 24.04, x64 and arm64: the first page, the example, a project opened by a
double-click, with a space and an umlaut in its name. [How](https://github.com/zaydiscold/isocratic/blob/main/.github/workflows/apps.yml)

| Behaviour | Built | Tried |
|---|---|---|
| Window 1440 x 920, at least 720 x 520, round buttons in the page's bar on a Mac | yes | M L |
| Menus: Open, Save, Save As, Print Report, Let Agents See, Quit, and the usual ones | yes | L by keys and mouse; M by command only |
| Open files and folders in the system's dialog | yes | M and L: the dialog opens. No file was picked in it |
| Drop files on the page | yes, by the web view | no |
| Project from the command line | yes, once, not twice | M L |
| Project by double click | yes | M through `open`; the click itself no |
| Save, and Save As in the system's dialog | yes | L whole; M saving whole, the dialog opened and cancelled |
| The page writes only where the person chose, and never sees a path | yes | tests, M |
| A failed save leaves the old file | yes | tests |
| Ask before losing work: close, Quit | yes | M L |
| Print with 42 point margins on a Mac | yes | M L up to the dialog, nothing was printed |
| Keys in the Keychain, three providers only | yes, Mac only as before | M |
| Agents' socket: this user only, five questions, 20 a second, 4 at once, 1 MB | yes, Mac and Linux as before | tests, M L |
| Top bar moves the window, double click makes it large | yes | L moving only |
| Links: the page copies the address, nothing opens | yes, the page does it | not again |
| Page goes nowhere else, opens no window, reaches only its own files and the assistants | yes | M |
| Watching a folder | 1.0.0 has no such thing | |

Different on purpose:

- Quit from the Dock and shutting the Mac down ask about unsaved work too. 1.0.0 lost it.
- When one of several projects cannot be read, the others still open.
- The page's rules are also sent with every file, so a page put in later cannot loosen them.

Different by need:

- macOS 11 or later, the first system for Apple chips. The compiler asks for macOS 15 unless told
  otherwise, so `pack/mac.sh` sets `MACOSX_DEPLOYMENT_TARGET`. Every system function the app links to and every
  AppKit and WebKit method it calls is declared for macOS 11 or earlier, except one that newer systems
  call on us. It has only been run on macOS 27.
- Apple chips only (1.0.0: Intel too, from 10.13): the compiler cannot build for Intel yet ([blood#179](https://github.com/anomalyco/blood/issues/179)).
- The Mac may ask once whether the app may use keys that 1.0.0 stored, because the signature changed.

The identifier and the page's address are the same as in 1.0.0, so theme and settings should carry
over. That was not tried, since it needs the real app's data.

## Sizes

In bytes. As released, 25 December 2026.

| | 1.0.0 | Now |
|---|---:|---:|
| Mac dmg, as published (both chips) | 8,018,052 | |
| Mac dmg, Apple chip, both packed the same way | 3,137,822 | 2,383,290 |
| Mac app, Apple chip, on disk | 8,676,681 | 7,488,306 |
| Linux deb, x64 | 4,038,300 | 2,139,828 |
| Windows | 3,281,767 (installer) | 2,237,212 (installer) |
| AppImage | 82,381,304 | not built |

The programs themselves are 0.44 MB (Mac), 0.46 MB (Linux) and 0.38 MB (Windows).

## Time and memory on the Mac

Medians of five starts each, in turn, both apps from copies with identifiers of their own. The Mac was
busy (load about 130) and its screen locked, so compare the columns and do not read them as absolute.

| | 1.0.0 | Now |
|---|---:|---:|
| Window on the screen | 324 ms | 297 ms |
| Engine ready and project taken | 599 ms | 507 ms |
| Memory with nothing open, with the web view's processes | 181 MB | 157 MB |
| Memory with one run open | 189 MB | 166 MB |
