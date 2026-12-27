// SPDX-License-Identifier: GPL-3.0-or-later
// Helpers for the scenarios, which run inside a headless GNOME Shell.

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as Scripting from 'resource:///org/gnome/shell/ui/scripting.js';

const APP_ID = 'io.github.costaindustries_source.Puntina';
const APP_PATH = '/io/github/costaindustries_source/Puntina';
const EXTENSION = 'puntina@costaindustries-source.github.io';
const env = name => GLib.getenv(name);
/** What the application needs to run here, however it is started. */
const APP_ENVIRONMENT = {
    WAYLAND_DISPLAY: 'gnome-shell-test-display',
    GDK_BACKEND: 'wayland',
    // GNOME's tool gives the shell its own data directory.
    XDG_DATA_HOME: env('PUNTINA_DATA'),
    XDG_CACHE_HOME: `${env('HOME')}/.cache`,
    // Shared with the shell, as in a real session.
    XDG_CONFIG_HOME: env('XDG_CONFIG_HOME'),
    GSETTINGS_BACKEND: env('GSETTINGS_BACKEND'),
};

export const DATABASE = `${env('PUNTINA_DATA')}/puntina/notes.db`;
export const sleep = Scripting.sleep;

Gio._promisify(Shell.Screenshot.prototype, 'screenshot');
Gio._promisify(Gio.Subprocess.prototype, 'communicate_utf8_async');
Gio._promisify(Gio.Subprocess.prototype, 'wait_async');
Gio._promisify(Gio.DBusConnection.prototype, 'call');

let failures = 0;

export function check(description, ok, detail = '') {
    if (!ok)
        failures++;
    print(`${ok ? 'ok    ' : 'NOT OK'} ${description}${detail ? `  [${detail}]` : ''}`);
}

export async function waitFor(description, condition, timeoutMs = 20000) {
    for (let waited = 0; waited < timeoutMs; waited += 50) {
        // eslint-disable-next-line no-await-in-loop
        const value = await condition();
        if (value)
            return value;
        // eslint-disable-next-line no-await-in-loop
        await sleep(50);
    }
    throw new Error(`Timed out waiting for: ${description}`);
}

/** Wraps a scenario: closes the overview, and turns failed checks into an error. */
export function scenario(steps) {
    return async () => {
        createDevices();
        await Gio.DBus.session.call('org.freedesktop.DBus', '/org/freedesktop/DBus',
            'org.freedesktop.DBus', 'UpdateActivationEnvironment',
            new GLib.Variant('(a{ss})', [APP_ENVIRONMENT]),
            null, Gio.DBusCallFlags.NONE, -1, null);
        Main.overview.hide();
        await waitFor('the overview to close', () => !Main.overview.visible);
        await steps();
        print(`RESULT: ${failures === 0 ? 'PASS' : `FAIL (${failures})`}`);
        if (failures)
            throw new Error(`${failures} checks failed`);
    };
}

/** Starts a program that opens its windows here. */
export function spawn(...command) {
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    for (const [name, value] of Object.entries(APP_ENVIRONMENT))
        launcher.setenv(name, value, true);
    return launcher.spawnv(command);
}

export function launchApp(...options) {
    return spawn('puntina', ...options);
}

/** Stops the application for a while, as if the computer were very slow. */
export async function setFrozen(app, frozen) {
    await Gio.Subprocess.new(['kill', frozen ? '-STOP' : '-CONT', app.get_identifier()],
        Gio.SubprocessFlags.NONE).wait_async(null);
}

export function extensionState() {
    return Main.extensionManager.lookup(EXTENSION)?.state;
}

export async function setExtensionEnabled(enabled) {
    if (enabled)
        Main.extensionManager.enableExtension(EXTENSION);
    else
        Main.extensionManager.disableExtension(EXTENSION);
    await waitFor(`the extension to be ${enabled ? 'on' : 'off'}`,
        () => (extensionState() === 1) === enabled);
}

export function windows() {
    return global.display.list_all_windows().filter(w =>
        w.get_wm_class() === APP_ID && w.get_frame_rect().width > 0);
}

export function findWindow(title) {
    return windows().find(w => w.get_title() === title);
}

export async function waitWindow(title) {
    const window = await waitFor(`window "${title}"`, () => findWindow(title));
    await sleep(400);
    return window;
}

export function waitGone(title) {
    return waitFor(`window "${title}" to close`, () => !findWindow(title));
}

export async function focus(window) {
    window.activate(global.get_current_time());
    await waitFor('focus', () => global.display.focus_window === window);
    await sleep(200);
}

/** Activates an action of the application, or of one of its windows. */
export async function action(name, {window = null, target = null} = {}) {
    await Gio.DBus.session.call(APP_ID,
        window ? window.get_gtk_window_object_path() : APP_PATH,
        'org.gtk.Actions', 'Activate',
        new GLib.Variant('(sava{sv})', [name, target ? [target] : [], {}]),
        null, Gio.DBusCallFlags.NONE, 5000, null);
    await sleep(300);
}

let keyboard, pointer;

function createDevices() {
    const seat = global.stage.get_context().get_backend().get_default_seat();
    keyboard = seat.create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
    pointer = seat.create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
}

export async function press(...keyvals) {
    const now = () => GLib.get_monotonic_time();
    for (const key of keyvals)
        keyboard.notify_keyval(now(), key, Clutter.KeyState.PRESSED);
    for (const key of keyvals.reverse())
        keyboard.notify_keyval(now(), key, Clutter.KeyState.RELEASED);
    await sleep(40);
}

export async function type(text) {
    for (const char of text) {
        // eslint-disable-next-line no-await-in-loop
        await press(char === '\n'
            ? Clutter.KEY_Return : Clutter.unicode_to_keysym(char.codePointAt(0)));
    }
}

export async function movePointer(x, y) {
    pointer.notify_absolute_motion(GLib.get_monotonic_time(), x, y);
    await sleep(400);
}

export async function click(x, y) {
    await movePointer(x, y);
    pointer.notify_button(GLib.get_monotonic_time(),
        Clutter.BUTTON_PRIMARY, Clutter.ButtonState.PRESSED);
    pointer.notify_button(GLib.get_monotonic_time(),
        Clutter.BUTTON_PRIMARY, Clutter.ButtonState.RELEASED);
    await sleep(400);
}

export async function drag(fromX, fromY, toX, toY) {
    await movePointer(fromX, fromY);
    pointer.notify_button(GLib.get_monotonic_time(),
        Clutter.BUTTON_PRIMARY, Clutter.ButtonState.PRESSED);
    await sleep(100);
    for (let step = 1; step <= 20; step++) {
        pointer.notify_absolute_motion(GLib.get_monotonic_time(),
            fromX + (toX - fromX) * step / 20, fromY + (toY - fromY) * step / 20);
        // eslint-disable-next-line no-await-in-loop
        await sleep(20);
    }
    await sleep(100);
    pointer.notify_button(GLib.get_monotonic_time(),
        Clutter.BUTTON_PRIMARY, Clutter.ButtonState.RELEASED);
    await sleep(700);
}

export async function screenshot(name) {
    await sleep(300);
    const file = Gio.File.new_for_path(`${env('PUNTINA_OUTPUT')}/${name}.png`);
    const stream = file.replace(null, false, Gio.FileCreateFlags.NONE, null);
    await new Shell.Screenshot().screenshot(false, stream);
    stream.close(null);
}

/** Runs Python code with the path of the database as argument. */
export function python(code) {
    return Gio.Subprocess.new(['python3', '-I', '-c', code, DATABASE],
        Gio.SubprocessFlags.STDOUT_PIPE);
}

/** Reads rows straight from the database, as proof of what is on disk. */
export async function query(sql) {
    const [output] = await python(`
import json, sqlite3, sys
with sqlite3.connect(sys.argv[1]) as db:
    print(json.dumps(db.execute(${JSON.stringify(sql)}).fetchall()))
`).communicate_utf8_async(null, null);
    return JSON.parse(output);
}
