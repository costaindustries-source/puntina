// SPDX-License-Identifier: GPL-3.0-or-later
// Helpers shared by the automation scripts, which run inside GNOME Shell.

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as Scripting from 'resource:///org/gnome/shell/ui/scripting.js';

export const APP_ID = 'io.github.costaindustries_source.Puntina';
const PROTOTYPE_DIR = GLib.getenv('PUNTINA_PROTOTYPE_DIR');
const OUTPUT_DIR = GLib.getenv('PUNTINA_OUTPUT_DIR');

Gio._promisify(Shell.Screenshot.prototype, 'screenshot');

const started = GLib.get_monotonic_time();
let failures = 0;

export function check(description, ok, detail = '') {
    if (!ok)
        failures++;
    const seconds = ((GLib.get_monotonic_time() - started) / 1e6).toFixed(1);
    print(`${ok ? 'ok    ' : 'NOT OK'} ${seconds}s ${description}${detail ? `  [${detail}]` : ''}`);
}

export function finishChecks(phase) {
    print(`RESULT ${phase}: ${failures === 0 ? 'PASS' : `FAIL (${failures})`}`);
    if (failures)
        throw new Error(`${failures} checks failed`);
}

export async function waitFor(description, condition, timeoutMs = 10000) {
    for (let waited = 0; waited < timeoutMs; waited += 50) {
        const value = condition();
        if (value)
            return value;
        // eslint-disable-next-line no-await-in-loop
        await Scripting.sleep(50);
    }
    throw new Error(`Timed out waiting for: ${description}`);
}

/** Starts the prototype application showing the given notes. */
export function launchApp(...noteIds) {
    return launch({}, noteIds);
}

/** Starts another process that claims to be the application, but is not. */
export function launchImpostor(noteId) {
    return launch({PUNTINA_TEST_IMPOSTOR: '1'}, [noteId]);
}

function launch(environment, noteIds) {
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('WAYLAND_DISPLAY', 'gnome-shell-test-display', true);
    launcher.setenv('GDK_BACKEND', 'wayland', true);
    launcher.setenv('XDG_DATA_HOME', GLib.getenv('PUNTINA_APP_DATA'), true);
    for (const [name, value] of Object.entries(environment))
        launcher.setenv(name, value, true);
    return launcher.spawnv(
        ['gjs', '-m', `${PROTOTYPE_DIR}/app/puntina-prototype.js`, ...noteIds]);
}

export function findNote(noteId) {
    return global.display.list_all_windows().find(
        w => w.get_title() === `Puntina ${noteId}` && w.get_frame_rect().width > 0);
}

export function waitNote(noteId) {
    return waitFor(`note ${noteId}`, () => findNote(noteId));
}

export function position(window) {
    const {x, y} = window.get_frame_rect();
    return `${x},${y}`;
}

export function isTopmost(window) {
    const stacked = global.display.sort_windows_by_stacking(
        global.display.list_all_windows().filter(w => w.get_frame_rect().width > 0));
    return stacked.at(-1) === window;
}

export function activateAction(windowNumber, action) {
    Gio.DBus.session.call_sync(APP_ID,
        `/io/github/costaindustries_source/Puntina/window/${windowNumber}`,
        'org.gtk.Actions', 'Activate',
        new GLib.Variant('(sava{sv})', [action, [], {}]),
        null, Gio.DBusCallFlags.NONE, -1, null);
}

export async function leaveOverview() {
    Main.overview.hide();
    await waitFor('overview to close', () => !Main.overview.visible);
    await Scripting.waitLeisure();
}

/** Drags with a virtual mouse, going through the same input path as a real one. */
export async function drag(fromX, fromY, toX, toY) {
    const seat = global.stage.get_context().get_backend().get_default_seat();
    const pointer = seat.create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
    const now = () => GLib.get_monotonic_time();
    const steps = 20;

    // The first motion makes the seat announce a pointer; let clients bind it.
    pointer.notify_absolute_motion(now(), fromX - 1, fromY);
    await Scripting.sleep(500);
    pointer.notify_absolute_motion(now(), fromX, fromY);
    await Scripting.sleep(100);
    pointer.notify_button(now(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.PRESSED);
    await Scripting.sleep(100);
    for (let i = 1; i <= steps; i++) {
        pointer.notify_absolute_motion(now(),
            fromX + (toX - fromX) * i / steps, fromY + (toY - fromY) * i / steps);
        // eslint-disable-next-line no-await-in-loop
        await Scripting.sleep(20);
    }
    pointer.notify_button(now(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.RELEASED);
    await Scripting.sleep(600);
}

export async function screenshot(name) {
    await Scripting.waitLeisure();
    const file = Gio.File.new_for_path(`${OUTPUT_DIR}/${name}.png`);
    const stream = file.replace(null, false, Gio.FileCreateFlags.NONE, null);
    await new Shell.Screenshot().screenshot(false, stream);
    stream.close(null);
}
