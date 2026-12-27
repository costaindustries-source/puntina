// SPDX-License-Identifier: GPL-3.0-or-later
// Where notes are: above other windows, and on the right monitor. The shell of this
// scenario has two: 1280x720 and, on its right, 1024x768.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as Scripting from 'resource:///org/gnome/shell/ui/scripting.js';

import * as T from './harness.js';

export const METRICS = {};
const {check} = T;

const position = window => {
    const {x, y} = window.get_frame_rect();
    return `${x},${y}`;
};
const saved = async () => (await T.query('SELECT monitor, x, y FROM note'))[0];
const monitorCount = () => Main.layoutManager.monitors.length;

function displayConfig(method, parameters) {
    return Gio.DBus.session.call('org.gnome.Mutter.DisplayConfig',
        '/org/gnome/Mutter/DisplayConfig', 'org.gnome.Mutter.DisplayConfig', method,
        parameters, null, Gio.DBusCallFlags.NONE, -1, null);
}

/** Connects only some monitors: `[[index, x], …]`, the first one is the primary. */
async function setMonitors(...wanted) {
    const [serial, monitors] =
        (await displayConfig('GetCurrentState', null)).recursiveUnpack();
    const byConnector = monitors.sort((a, b) => a[0][0].localeCompare(b[0][0]));
    const logical = wanted.map(([index, x], order) => {
        const [[connector], modes] = byConnector[index];
        return [x, 0, 1, 0, order === 0, [[connector, modes[0][0], {}]]];
    });
    await displayConfig('ApplyMonitorsConfig',
        new GLib.Variant('(uua(iiduba(ssa{sv}))a{sv})', [serial, 1, logical, {}]));
    await T.waitFor(`${wanted.length} monitors`, () => monitorCount() === wanted.length);
    // The extension waits a moment, in case other monitors follow.
    await T.sleep(1200);
}

/** Records where the windows of the application are in every painted frame. */
function recordFrames() {
    const seen = [];
    const id = global.stage.connect('after-paint', () => {
        for (const window of T.windows()) {
            const actor = window.get_compositor_private();
            if (actor?.mapped && actor.opacity > 0)
                seen.push(position(window));
        }
    });
    return () => {
        global.stage.disconnect(id);
        return seen;
    };
}

async function restart(app) {
    app.force_exit();
    await T.waitFor('the app to exit', () => T.windows().length === 0);
    const stop = recordFrames();
    const started = T.launchApp();
    const note = await T.waitWindow('Casa');
    await T.sleep(600);
    return [started, note, stop()];
}

export const run = T.scenario(async () => {
    check('there are two monitors', monitorCount() === 2,
        Main.layoutManager.monitors.map(m => `${m.width}x${m.height}+${m.x}`).join(' '));
    await T.setExtensionEnabled(true);

    let app = T.launchApp();
    const list = await T.waitWindow('Puntina');
    check('the list is not treated as a note', !list.is_on_all_workspaces());
    list.move_frame(true, 20, 60);
    await T.action('new-note');
    let note = await T.waitFor('a new note',
        () => T.windows().find(w => w.get_title() !== 'Puntina'));
    await T.focus(note);
    await T.type('Casa');
    await T.waitWindow('Casa');
    check('a new note is above, on every workspace',
        note.is_above() && note.is_on_all_workspaces());
    check('its position is known even if nobody moved it', (await saved())[0] !== null,
        JSON.stringify(await saved()));

    // The pin works both ways.
    await T.action('pinned', {window: note});
    await T.waitFor('the note to be released', () => !note.is_above());
    check('releasing the pin releases the note', !note.is_on_all_workspaces());
    await T.action('pinned', {window: note});
    await T.waitFor('the note to be above again', () => note.is_above());

    // Drag it with the mouse to the second monitor.
    let from = note.get_frame_rect();
    await T.drag(from.x + 110, from.y + 18, 1280 + 500 + 110, 200 + 18);
    const there = position(note);
    let [monitor, x, y] = await saved();
    check('the mouse moves a note to the other monitor', note.get_monitor() === 1, there);
    check('its position is saved relative to that monitor',
        `${1280 + x},${y}` === there, `${monitor} ${x},${y}`);

    // It stays above a window that has the focus, on another workspace too.
    await Scripting.createTestWindow({width: 900, height: 600});
    await Scripting.waitTestWindows();
    const cover = await T.waitFor('a window to cover the note', () =>
        global.display.list_all_windows().find(w =>
            w !== note && w !== list && w.get_frame_rect().width > 500));
    cover.move_frame(true, 1280 + 60, 60);
    cover.activate(global.get_current_time());
    await T.sleep(500);
    const stack = global.display.sort_windows_by_stacking(global.display.list_all_windows());
    check('a note stays above the active window',
        global.display.focus_window === cover && stack.indexOf(note) > stack.indexOf(cover) &&
        note.get_frame_rect().overlap(cover.get_frame_rect()));
    await T.screenshot('placement-1-above-active-window');
    await Scripting.destroyTestWindows();

    // After a restart it is in the same place, from the first frame.
    let frames;
    list.delete(global.get_current_time());
    [app, note, frames] = await restart(app);
    check('a restart does not move the note', position(note) === there && note.is_above(),
        position(note));
    const wrong = frames.filter(frame => frame !== there);
    check('nor does it show it elsewhere for a moment', wrong.length === 0,
        `${wrong.length} of ${frames.length} frames${wrong.length ? ` at ${wrong[0]}` : ''}`);

    // Unplug the monitor: the note is still visible, but its place is not forgotten.
    const before = JSON.stringify(await saved());
    await setMonitors([0, 0]);
    let frame = note.get_frame_rect();
    check('without its monitor the note moves to the primary one',
        frame.x >= 0 && frame.x + frame.width <= 1280 &&
        frame.y >= 0 && frame.y + frame.height <= 720 && note.is_above(), position(note));
    check('but its place is not forgotten', JSON.stringify(await saved()) === before);
    await T.screenshot('placement-2-unplugged');
    await setMonitors([0, 0], [1, 1280]);
    check('when the monitor is back the note is back', position(note) === there,
        position(note));

    // Rearranged monitors: the note follows its own.
    await setMonitors([0, 1024], [1, 0]);
    check('a note follows its monitor when it is rearranged',
        position(note) === `${x},${y}`, position(note));
    await setMonitors([0, 0], [1, 1280]);
    check('and back again', position(note) === there, position(note));

    // The same while Puntina is not running.
    app.force_exit();
    await T.waitFor('the app to exit', () => T.windows().length === 0);
    await setMonitors([0, 0]);
    app = T.launchApp();
    note = await T.waitWindow('Casa');
    await T.sleep(600);
    check('starting without the monitor shows the note on the primary one',
        note.get_monitor() === 0 && JSON.stringify(await saved()) === before, position(note));
    await setMonitors([0, 0], [1, 1280]);
    check('and it goes home when the monitor appears', position(note) === there,
        position(note));

    // Moving it while its monitor is away is a choice: that is its new home.
    await setMonitors([0, 0]);
    from = note.get_frame_rect();
    await T.drag(from.x + 110, from.y + 18, 100 + 110, 300 + 18);
    const chosen = position(note);
    await setMonitors([0, 0], [1, 1280]);
    [monitor, x, y] = await saved();
    check('a note moved meanwhile stays where the user put it',
        position(note) === chosen && `${x},${y}` === chosen, `${position(note)}, ${chosen}`);

    // GNOME turns extensions off when the screen is locked, and on again after.
    note.move_frame(true, 640, 200);
    await T.setExtensionEnabled(false);
    check('without the extension the note is an ordinary window',
        !note.is_above() && !note.is_on_all_workspaces());
    await T.sleep(300);
    [, x, y] = await saved();
    check('turning it off does not lose the last move', `${x},${y}` === '640,200', `${x},${y}`);
    await T.setExtensionEnabled(true);
    await T.waitFor('the note to be above again', () => note.is_above());
    check('turning it on does not move the note', position(note) === '640,200');

    // Another program with the same identity gets nothing.
    const impostor = T.spawn('gjs', '-m', `${GLib.getenv('PUNTINA_TESTS')}/impostor.js`);
    const fake = await T.waitWindow('Impostor');
    await T.sleep(800);
    check('the impostor claims the same window',
        fake.get_gtk_window_object_path() === note.get_gtk_window_object_path() &&
        fake.get_gtk_application_id() === note.get_gtk_application_id());
    check('another program cannot pass for Puntina', !fake.is_above());
    impostor.force_exit();
    app.force_exit();
});
