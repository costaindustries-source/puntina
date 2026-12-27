# ADR 0001: Application plus GNOME Shell extension

- **Status:** accepted
- **Date:** 2026-12-27

## Context

Puntina shows notes that stay visible above other windows and come back where the
user left them. The target is Ubuntu 26.04 LTS: GNOME 50, Wayland only.

On Wayland a client cannot raise itself above other windows or choose its position.
What Mutter 50 offers was checked on the target system:

- It does not advertise `wlr-layer-shell`, the protocol other compositors provide
  for this kind of window.
- Its session management protocol, which would restore positions, is still
  experimental and controlled by a debug variable
  (`MUTTER_DEBUG_SESSION_MANAGEMENT_PROTOCOL`).
- Code running inside GNOME Shell can do both. Ubuntu's own desktop icons extension
  works this way.

## Decision

1. **Two components.** An ordinary GTK 4 application owns the notes and all the
   data. A minimal GNOME Shell extension applies placement and stores nothing.
2. **The application is the source of truth.** For each note window the extension
   asks the application over D-Bus where it goes and whether it is pinned, and
   reports back when the user moves it. Windows are matched through the D-Bus object
   path GTK already publishes for every application window.
3. **The extension checks who it is talking to.** Any client can claim any
   application ID, so the extension compares the process behind the window with the
   process that owns the application's bus name.
4. **It degrades gracefully.** Without the extension, notes are ordinary windows.
5. **One application process.** Domain logic, storage and interface are separate
   Rust crates, not separate services. A single-user desktop tool gains nothing from
   a daemon or a server.

| Concern | Choice |
|---|---|
| Language | Rust for the application, JavaScript for the extension |
| Interface | GTK 4, libadwaita |
| Storage | SQLite, versioned migrations, backup before each migration |
| Preferences | GSettings, so administrators can lock them |
| Build | Meson and Cargo |
| Distribution | Debian package |
| Application ID | `io.github.costaindustries_source.Puntina` |
| License | GPL-3.0-or-later |

## Alternatives considered

- **Application only.** Simpler, but the user would have to choose "Always on Top"
  from the window menu for every note, every time, and positions would be lost.
- **Extension only.** A single component, but notes and their data would live inside
  the GNOME Shell process, where a fault affects the whole desktop.
- **Python instead of Rust.** Faster to write, but more mistakes surface only at run
  time.
- **Flatpak or Snap.** Neither can install the extension together with the
  application.

## Consequences

- The extension must be checked against every new major version of GNOME.
- After the first installation the user has to log out and back in, because GNOME
  Shell on Wayland cannot be restarted in place.

## Evidence

The prototype in [`prototype/`](../../prototype) runs in a headless GNOME Shell 50.1
and checks that a pinned note:

- stays above an active window and appears on every workspace;
- can be moved with the (simulated) mouse, and returns to the same position after the
  application restarts and in a new GNOME Shell process;
- is released when it is unpinned or the extension is disabled, and pinned again when
  the extension comes back;
- is not confused with a window from another process making the same claims. With the
  process check removed, this test fails, as it should.

Not covered yet: several monitors, fractional scaling, a monitor being unplugged,
whether a note is briefly visible in the wrong place before it is moved, and use in a
real desktop session.
