# Puntina

*[Leggi in italiano](README.it.md)*

Sticky notes that stay on your screen, for GNOME on Wayland. "Puntina" is Italian
for thumbtack.

> **Status: early prototype.** There is nothing to install yet. The repository
> currently contains the architecture and a throwaway prototype that proves the
> riskiest part of it. Developed and tested on Ubuntu 26.04 with GNOME 50.

![A pinned note above the active window, in the prototype](docs/images/prototype-pinned-note.png)

## How it works

On Wayland an application cannot keep its own windows above the others, nor choose
where they appear: only the compositor can. Puntina is therefore made of two parts.

- **The application** shows the notes and owns all the data. Without the extension
  it still works, and notes behave like ordinary windows.
- **A small GNOME Shell extension** keeps pinned notes above other windows, shows
  them on every workspace and restores their position. It stores nothing.

The two talk over D-Bus. The reasons behind this design, and the alternatives that
were rejected, are in [ADR 0001](docs/adr/0001-architecture.md).

## Roadmap

1. Prototype of pinning and position restore: **done**
2. Core logic and SQLite storage, in Rust
3. GTK 4 and libadwaita interface
4. GNOME integration: search, global shortcut, start at login, multiple monitors
5. Debian package, AppArmor profile and updates through APT

## Try the prototype

On a system with GNOME Shell 50, GJS, GTK 4 and libadwaita (all part of a standard
Ubuntu 26.04 desktop):

```bash
git clone https://github.com/costaindustries-source/puntina.git
cd puntina
prototype/tests/run.sh
```

This starts a separate, invisible GNOME Shell, runs the checks in it and saves logs
and screenshots in `prototype/output/`. It does not install anything and does not
touch the desktop you are using.

## Contributing

Issues and pull requests are welcome, in English or Italian. While the project is
this young, please open an issue before starting anything large.

## License

[GPL-3.0-or-later](LICENSE).
