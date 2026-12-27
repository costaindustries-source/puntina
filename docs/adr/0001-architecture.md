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
4. **It degrades gracefully.** Without the extension, notes are ordinary windows. The
   application says so, and can turn the extension on.
5. **One application process.** Domain logic, storage and interface are separate
   Rust crates, not separate services. A single-user desktop tool gains nothing from
   a daemon or a server.
6. **Positions are relative to a monitor**, identified by its manufacturer, model and
   serial number, then by its connector. When GNOME moves a note because its monitor
   was unplugged, the saved position does not change: the note goes back when the
   monitor does. Only a move made by the user is saved.
7. **GNOME starts the application on demand**, through D-Bus activation, for a search
   in the overview or for the global shortcut. The extension listens for the shortcut,
   because the alternative, the global shortcuts portal, needs the application to be
   running all the time.
8. **The application decides whether to start at login.** A system-wide autostart file
   always runs it, and it exits at once if the user does not want it or no note was on
   screen. The `AutostartCondition` key would avoid starting it, but on Ubuntu 26.04
   the program that evaluates its GSettings conditions is not installed.
9. **The application is confined, the extension is trusted.** An AppArmor profile
   gives the application its notes, the graphics and a list of D-Bus calls, and
   nothing else: no network, no other programs, no other files. Extensions run inside
   GNOME Shell and cannot be confined, one more reason to keep this one small. It
   receives positions, never the text of notes.
10. **Updates come from a signed APT archive** made of static files, so it can be a
    folder on one computer or a web page. The signing key stays with the maintainer,
    protected by a password, and not on a build server: publishing is a deliberate
    act. The public key has its own package, so that it can be renewed by an update.
11. **Packages do not depend on GNOME 50**, they recommend it. When GNOME 51 arrives,
    Puntina does not hold back the system: the extension stays off until an update
    supports it, and notes are ordinary windows meanwhile.

| Concern | Choice |
|---|---|
| Language | Rust for the application, JavaScript for the extension |
| Interface | GTK 4, libadwaita |
| Storage | SQLite, versioned migrations, backup before each migration |
| Preferences | GSettings, so administrators can lock them |
| Build | Meson and Cargo |
| Distribution | Debian package, signed APT archive |
| Security | AppArmor profile, no network, no telemetry |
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
  Shell on Wayland cannot be restarted in place. An update of the extension takes
  effect at the next login, too.
- Rust libraries are compiled into the program, so a security fix in one of them
  needs a new version of Puntina. GTK, SQLite and the other system libraries are
  updated by Ubuntu.
- Who loses the signing key cannot publish updates any more, and who steals it can
  publish them to everyone.

## Evidence

A prototype proved the idea first; it is in the
[history of the repository](https://github.com/costaindustries-source/puntina/tree/6c510f1/prototype).
The tests in [`tests/e2e/`](../../tests/e2e) now check the real application and
extension in a headless GNOME Shell 50.1 with two monitors. A pinned note:

- stays above an active window and appears on every workspace;
- can be moved with the (simulated) mouse to another monitor, and returns to the same
  position after the application restarts, without being painted elsewhere first;
- moves to the primary monitor when its own is unplugged, and back when it returns;
  it follows its monitor when they are rearranged;
- is released when it is unpinned or the extension is disabled, and pinned again when
  the extension comes back;
- is not confused with a window from another process making the same claims.

![A note above the active window, on the second monitor](../images/placement.png)

A screen reader finds the windows, the name of every button and the text of the notes
on the accessibility bus.

[`tests/e2e/confined.sh`](../../tests/e2e/confined.sh) repeats all of this under the
AppArmor profile, then runs a program that tries to escape from it.
[`tests/package/run.sh`](../../tests/package/run.sh) installs, updates and removes the
packages, and checks that APT refuses an archive with another key or a package that
was changed.

Not covered yet: fractional scaling, real monitors, and use in a real desktop session.
