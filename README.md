# Puntina

*[Leggi in italiano](README.it.md)*

Sticky notes that stay on your screen, for GNOME on Wayland. "Puntina" is Italian
for thumbtack.

> **Status: first version.** Everything below works in automated tests, but it has not
> been used much in real desktop sessions yet. Developed and tested on Ubuntu 26.04
> with GNOME 50.

![A note with its menu open, next to the list of all notes](docs/images/notes.png)

## What it does

- **Notes stay above other windows**, on every workspace. Unpin the ones that should
  not.
- **They come back where you left them**, at login too, on the right monitor. If you
  unplug it, they move to the main one until it returns.
- **<kbd>Super</kbd>+<kbd>Alt</kbd>+<kbd>N</kbd> creates a note** from any application.
  You can change the shortcut.
- **The search in the GNOME overview finds them.** You can turn it off in the settings
  of GNOME, under Search.
- **Deleted notes go to a trash**, for 30 days unless you decide otherwise.

## Install

On Ubuntu 26.04, 64-bit Intel or AMD:

```bash
sudo wget -O /usr/share/keyrings/puntina-archive-keyring.asc \
    https://costaindustries-source.github.io/puntina/puntina-archive-keyring.asc
sudo wget -O /etc/apt/sources.list.d/puntina.sources \
    https://costaindustries-source.github.io/puntina/puntina.sources
sudo apt update
sudo apt install puntina
```

Then log out and in again, open Puntina and press **Turn On** to enable its GNOME
extension. Updates arrive with those of the system, and take full effect at the next
login.

`sudo apt purge puntina` removes it. Your notes stay in `~/.local/share/puntina`.

## Security

- **No network.** An AppArmor profile, enforced by the system, keeps the application
  from using the network, starting other programs and reading your documents. The GNOME
  extension is outside of it, as all extensions are; it never uses the text of the
  notes.
- **Signed packages.** APT refuses packages that were not signed with the
  [key of the project](debian/puntina-archive-keyring.asc).
- **Notes are readable only by you**, but they are not encrypted.

## How it works

On Wayland an application cannot keep its own windows above the others, nor choose
where they appear: only the compositor can. Puntina is therefore made of two parts.

- **The application** shows the notes and owns all the data. Without the extension
  it still works, and notes behave like ordinary windows.
- **A small GNOME Shell extension** keeps pinned notes above other windows, shows
  them on every workspace, restores their position and listens for the shortcut. It
  stores nothing.

The two talk over D-Bus. The reasons behind this design, and the alternatives that
were rejected, are in [ADR 0001](docs/adr/0001-architecture.md).

## Roadmap

1. Prototype of pinning and position restore: **done**
2. Core logic and SQLite storage, in Rust: **done**
3. GTK 4 and libadwaita interface: **done**
4. GNOME integration: search, global shortcut, start at login, multiple monitors:
   **done**
5. Debian package, AppArmor profile and updates through APT: **done**

## Build and run

```bash
sudo apt install cargo rustfmt rust-clippy libsqlite3-dev libgtk-4-dev \
    libadwaita-1-dev meson blueprint-compiler gettext
meson setup build -Dprofile=development
meson compile -C build
meson devenv -C build ./puntina
```

Run like this, without installing it, Puntina has no extension, so notes are ordinary
windows. To see the rest, run the tests below and look at their screenshots.

Notes are saved in `~/.local/share/puntina/notes.db`.

## Test

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
tests/e2e/run.sh build
```

The last command uses the real application and its extension, with a simulated
keyboard, mouse and second monitor, in separate, invisible GNOME Shells. It installs
nothing and does not touch the desktop you are using. Logs and screenshots are saved
in `build/e2e/`.

`tests/e2e/confined.sh build` runs the same tests under the AppArmor profile, then
checks that a program under that profile cannot escape. It asks for your password,
because only an administrator can load a profile.

## Build the packages

```bash
sudo apt install --no-install-recommends debhelper dh-apparmor apt-utils bubblewrap
packaging/build.sh build/packages
tests/package/run.sh build/packages
```

The last command installs, updates and removes the packages in a throwaway copy of
your system. To install the ones you built, without the archive:

```bash
sudo apt install ./build/packages/puntina_*.deb
```

A new version needs the same number in `debian/changelog`, `meson.build` and
`Cargo.toml`. `packaging/archive.sh` signs it and adds it to an archive, and
`packaging/publish.sh` publishes the archive. To get updates on your own computer
without publishing them, run `sudo packaging/use-local-archive.sh` once.

| Folder | Contents |
|---|---|
| `crates/puntina-core` | What a note is and which values are valid. No I/O. |
| `crates/puntina-store` | SQLite storage: migrations with backup, search, trash. |
| `crates/puntina-app` | The application and its windows. |
| `extension` | The GNOME Shell extension: pin, position, monitors and shortcut. |
| `data`, `po` | Settings, icon, translations and the files that connect it to GNOME. |
| `debian`, `packaging` | Packages, AppArmor profile and APT archive. |
| `tests/e2e` | Tests of the whole program inside GNOME Shell. |
| `tests/package` | Tests of installation, updates and removal. |

## Contributing

Issues and pull requests are welcome, in English or Italian. While the project is
this young, please open an issue before starting anything large.

## License

[GPL-3.0-or-later](LICENSE).
