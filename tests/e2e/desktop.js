// SPDX-License-Identifier: GPL-3.0-or-later
// Puntina as a part of GNOME: extension, search, global shortcut, start at login.

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import * as T from './harness.js';

export const METRICS = {};
const {check} = T;
const KEY = Clutter;
const settings = new Gio.Settings({schema_id: 'io.github.costaindustries_source.Puntina'});

const exited = () => T.waitFor('the app to exit', () => T.windows().length === 0);

async function searchInOverview(text) {
    Main.overview.show();
    await T.waitFor('the overview', () => Main.overview.visible && !Main.overview.animationInProgress);
    Main.overview.searchEntry.set_text(text);
    await T.sleep(2500);
}

/** The labels of the results of Puntina that are on screen. */
function results() {
    const labels = [];
    const visit = actor => {
        if (!actor.visible)
            return;
        if (actor.metaInfo)
            labels.push([actor.metaInfo.name, actor]);
        actor.get_children().forEach(visit);
    };
    visit(Main.overview.searchController ?? Main.uiGroup);
    return labels;
}

/** Whether the only note is pinned, as saved. */
async function pinned() {
    const [[value]] = await T.query('SELECT pinned FROM note');
    return value;
}

export const run = T.scenario(async () => {
    // The first time the extension is off: the application says it and can turn it on.
    check('the extension is installed but off', T.extensionState() !== undefined &&
        T.extensionState() !== 1, `state ${T.extensionState()}`);
    let app = T.launchApp();
    const list = await T.waitWindow('Puntina');
    await T.sleep(500);
    await T.screenshot('desktop-1-extension-off');

    // The note says it too, next to the pin. It was born pinned, so this click releases it,
    // but who clicks there wants it above.
    await T.action('new-note');
    const blank = await T.waitFor('a blank note',
        () => T.windows().find(w => w.get_title() !== 'Puntina'));
    await T.focus(blank);
    const pin = blank.get_frame_rect();
    await T.click(pin.x + 18, pin.y + 18);
    await T.sleep(700);
    await T.screenshot('desktop-1b-pin-without-extension');
    check('a click on the pin releases the note', await pinned() === 0);
    check('the note is not above', !blank.is_above());
    await T.press(KEY.KEY_Return);
    await T.waitFor('the extension to start', () => T.extensionState() === 1);
    check('the pin can turn the extension on', true);
    await T.waitFor('the note to stay above', () => blank.is_above());
    check('and pins the note', await pinned() === 1);
    await T.sleep(500);
    await T.screenshot('desktop-1c-pin-with-extension');

    // From now on the pin only does its work, and who is writing goes on.
    await T.click(pin.x + 18, pin.y + 18);
    await T.waitFor('the note to be released', () => !blank.is_above());
    await T.type('ciao');
    await T.waitWindow('ciao');
    check('with the extension the pin says nothing', await pinned() === 0);
    await T.press(KEY.KEY_Control_L, KEY.KEY_a);
    await T.press(KEY.KEY_BackSpace);
    await T.press(KEY.KEY_Control_L, KEY.KEY_w);
    await T.waitFor('the blank note to close', () => T.windows().length === 1);

    await T.setExtensionEnabled(false);
    await T.sleep(500);
    await T.focus(list);
    const frame = list.get_frame_rect();
    await T.click(frame.x + frame.width / 2, frame.y + 117);
    await T.waitFor('the extension to start', () => T.extensionState() === 1);
    check('one click turns the extension on', true);
    await T.sleep(500);
    await T.screenshot('desktop-2-extension-on');

    // Two notes, one of them closed.
    for (const text of ['Spesa\ncomprare le cialde', 'Dentista\ndomani alle nove']) {
        // eslint-disable-next-line no-await-in-loop
        await T.action('new-note');
        // eslint-disable-next-line no-await-in-loop
        const note = await T.waitFor('a new note', () => T.windows().find(
            w => !['Puntina', 'Spesa'].includes(w.get_title())));
        // eslint-disable-next-line no-await-in-loop
        await T.focus(note);
        // eslint-disable-next-line no-await-in-loop
        await T.type(text);
        // eslint-disable-next-line no-await-in-loop
        await T.sleep(600);
    }
    await T.press(KEY.KEY_Control_L, KEY.KEY_w);
    await T.waitGone('Dentista');
    await T.action('quit');
    await exited();

    // Searching starts the application, which shows no windows for it.
    await searchInOverview('SPE');
    let found = results();
    await T.screenshot('desktop-3-search');
    check('notes appear in the search of GNOME', found.some(([name]) => name === 'Spesa'),
        found.map(([name]) => name).join(', '));
    check('searching opens no windows', T.windows().length === 0);
    Main.overview.searchEntry.set_text('');
    await searchInOverview('nove');
    await T.screenshot('desktop-3b-search-text');
    found = results();
    const [, result] = found.find(([name]) => name === 'Dentista') ?? [];
    check('the whole text is searched', result !== undefined);
    result?.activate();
    const dentist = await T.waitWindow('Dentista');
    await T.sleep(500);
    check('a result opens its note, ready to write', global.display.focus_window === dentist,
        global.display.focus_window?.get_title());
    check('and only that one', T.windows().length === 1);
    await T.waitFor('the overview to close', () => !Main.overview.visible);

    // Opening the application now brings back the rest, once.
    T.launchApp();
    await T.waitWindow('Spesa');
    check('starting the app does not open a note twice', T.windows().length === 2,
        T.windows().map(w => w.get_title()).join(', '));

    // The provider can also show the whole list.
    await Gio.DBus.session.call('io.github.costaindustries_source.Puntina',
        '/io/github/costaindustries_source/Puntina/SearchProvider',
        'org.gnome.Shell.SearchProvider2', 'LaunchSearch',
        new GLib.Variant('(asu)', [['cialde'], 0]), null, Gio.DBusCallFlags.NONE, -1, null);
    await T.waitWindow('Puntina');
    await T.sleep(500);
    await T.screenshot('desktop-4-launch-search');
    await T.action('quit');
    await exited();

    // The shortcut works when the application is not running.
    await T.press(KEY.KEY_Super_L, KEY.KEY_Alt_L, KEY.KEY_n);
    let note = await T.waitFor('a note from the shortcut', () => T.windows()[0]);
    await T.sleep(800);
    check('the global shortcut creates a note', T.windows().length === 1);
    check('ready to write', global.display.focus_window === note);
    await T.type('Al volo');
    note = await T.waitWindow('Al volo');
    check('and above other windows', note.is_above());

    // The shortcut can be changed from the preferences.
    await T.action('preferences');
    await T.sleep(700);
    await T.screenshot('desktop-5-preferences');
    const dialog = T.windows().find(w => !['Al volo'].includes(w.get_title()));
    check('notes do not cover the window in use', dialog.is_above() &&
        global.display.sort_windows_by_stacking([dialog, note])[1] === dialog);
    const box = dialog.get_frame_rect();
    await T.click(box.x + box.width / 2, box.y + 240);
    await T.screenshot('desktop-6-new-shortcut');
    check('not even when it opens a dialog', global.display.focus_window !== note &&
        global.display.sort_windows_by_stacking([dialog, note])[1] === dialog);
    await T.press(KEY.KEY_Control_L, KEY.KEY_Alt_L, KEY.KEY_j);
    await T.sleep(700);
    check('a new shortcut can be recorded',
        settings.get_strv('new-note-shortcut').join() === '<Control><Alt>j',
        settings.get_strv('new-note-shortcut').join());
    await T.screenshot('desktop-7-shortcut-changed');
    await T.focus(note);
    check('and it goes back to its place after', !dialog.is_above() && note.is_above());
    dialog.delete(global.get_current_time());
    await T.sleep(500);
    await T.press(KEY.KEY_Super_L, KEY.KEY_Alt_L, KEY.KEY_n);
    await T.sleep(1000);
    check('the old one stops working', T.windows().length === 1);
    await T.press(KEY.KEY_Control_L, KEY.KEY_Alt_L, KEY.KEY_j);
    await T.waitFor('a note from the new shortcut', () => T.windows().length === 2);
    check('the new one works', true);
    await T.action('quit');
    await exited();

    // At login.
    app = T.launchApp('--at-login');
    await T.waitWindow('Al volo');
    check('at login the notes left on screen come back',
        !T.findWindow('Puntina') && T.findWindow('Spesa') !== undefined,
        T.windows().map(w => w.get_title()).join(', '));
    await T.launchApp('--at-login').wait_async(null);
    await T.sleep(500);
    check('if it is already running nothing happens', !T.findWindow('Puntina'));
    app.force_exit();
    await exited();

    settings.set_boolean('start-at-login', false);
    Gio.Settings.sync();
    app = T.launchApp('--at-login');
    await app.wait_async(null);
    check('at login nothing starts if the user does not want it',
        app.get_successful() && T.windows().length === 0);
    settings.set_boolean('start-at-login', true);
    Gio.Settings.sync();
    await T.query('UPDATE note SET open = 0');
    app = T.launchApp('--at-login');
    await app.wait_async(null);
    check('nor if no note was on screen', app.get_successful());
});
