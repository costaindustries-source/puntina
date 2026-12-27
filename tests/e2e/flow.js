// SPDX-License-Identifier: GPL-3.0-or-later
// The life of a few notes, from an empty list to the trash.

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import * as T from './harness.js';

export const METRICS = {};
const {check} = T;
const KEY = Clutter;

export const run = T.scenario(async () => {
    const name = step => `flow-${GLib.getenv('PUNTINA_LOOK')}-${step}`;

    await T.setExtensionEnabled(true);
    let app = T.launchApp();
    let list = await T.waitWindow('Puntina');
    await T.screenshot(name('1-empty'));
    // Aside, so that it does not cover the notes.
    list.move_frame(true, 20, 60);

    // Write a note with the keyboard.
    await T.focus(list);
    await T.press(KEY.KEY_Control_L, KEY.KEY_n);
    const blank = await T.waitFor('a new note',
        () => T.windows().find(w => w.get_title() !== 'Puntina'));
    await T.focus(blank);
    await T.type('Spesa\nlatte\npane');
    const shopping = await T.waitWindow('Spesa');
    check('typed text reaches the disk', (await T.query('SELECT text FROM note'))[0][0] ===
        'Spesa\nlatte\npane');
    check('a new note is pinned and yellow', JSON.stringify(
        await T.query('SELECT pinned, color FROM note')) === '[[1,"yellow"]]');

    // At rest the buttons are hidden, with the pointer over the note they appear.
    const rect = shopping.get_frame_rect();
    await T.screenshot(name('2-note-active'));
    await T.movePointer(5, 700);
    await T.focus(list);
    await T.screenshot(name('3-note-at-rest'));
    await T.movePointer(rect.x + rect.width / 2, rect.y + rect.height - 20);
    await T.screenshot(name('4-note-with-pointer'));

    shopping.move_resize_frame(true, rect.x, rect.y, 200, 120);
    await T.screenshot(name('4b-smallest'));

    // Color and size.
    await T.focus(shopping);
    await T.press(KEY.KEY_F10);
    await T.sleep(400);
    await T.screenshot(name('5-menu'));
    await T.press(KEY.KEY_Escape);
    await T.action('color', {window: shopping, target: new GLib.Variant('s', 'blue')});
    await T.action('pinned', {window: shopping});
    shopping.move_resize_frame(true, rect.x, rect.y, 420, 330);
    await T.sleep(800);
    check('color, pin and size are saved', JSON.stringify(
        await T.query('SELECT color, pinned, width, height FROM note')) === '[["blue",0,420,330]]',
    JSON.stringify(await T.query('SELECT color, pinned, width, height FROM note')));

    // Two more notes: one stays blank and disappears when it is closed.
    for (const text of ['Chiamare Anna\ndomani mattina alle nove', '']) {
        // eslint-disable-next-line no-await-in-loop
        await T.action('new-note');
        // eslint-disable-next-line no-await-in-loop
        const note = await T.waitFor('another note', () => T.windows().find(
            w => !['Puntina', 'Spesa', 'Chiamare Anna'].includes(w.get_title())));
        // eslint-disable-next-line no-await-in-loop
        await T.focus(note);
        // eslint-disable-next-line no-await-in-loop
        await T.type(text);
        // eslint-disable-next-line no-await-in-loop
        await T.sleep(600);
        if (!text) {
            // eslint-disable-next-line no-await-in-loop
            await T.press(KEY.KEY_Control_L, KEY.KEY_w);
            // eslint-disable-next-line no-await-in-loop
            await T.sleep(600);
        }
    }
    check('a blank note leaves nothing behind',
        (await T.query('SELECT count(*) FROM note'))[0][0] === 2);
    await T.focus(list);
    await T.screenshot(name('6-list'));

    // Search.
    await T.press(KEY.KEY_Control_L, KEY.KEY_f);
    await T.type('MATT');
    await T.sleep(500);
    await T.screenshot(name('7-search'));
    await T.press(KEY.KEY_Escape);

    // Closing keeps the note in the list, not on screen.
    await T.focus(T.findWindow('Chiamare Anna'));
    await T.press(KEY.KEY_Control_L, KEY.KEY_w);
    await T.waitGone('Chiamare Anna');
    check('a closed note is still there', JSON.stringify(
        await T.query('SELECT open, trashed_at FROM note ORDER BY id')) === '[[1,null],[0,null]]');

    // Text typed right before quitting must not be lost.
    await T.focus(T.findWindow('Spesa'));
    await T.type('\nuova');
    await T.action('quit');
    await T.waitFor('the app to quit', () => T.windows().length === 0);
    const [[lastText]] = await T.query('SELECT text FROM note ORDER BY id');
    check('quitting saves the last words', lastText === 'Spesa\nlatte\npane\nuova',
        JSON.stringify(lastText));

    // Starting again brings back only what was open, as it was.
    app = T.launchApp();
    const again = await T.waitWindow('Spesa');
    const size = again.get_frame_rect();
    check('open notes come back with their size, closed ones do not',
        T.windows().length === 1 && size.width === 420 && size.height === 330,
        `${T.windows().length} windows, ${size.width}x${size.height}`);

    // Trash and undo.
    await T.action('trash', {window: again});
    check('a trashed note is marked on disk',
        (await T.query('SELECT trashed_at IS NOT NULL FROM note ORDER BY id'))[0][0] === 1);
    await T.screenshot(name('8-undo'));
    const box = again.get_frame_rect();
    await T.click(box.x + box.width / 2, box.y + box.height / 2 + 20);
    check('undo brings the note back',
        (await T.query('SELECT trashed_at FROM note ORDER BY id'))[0][0] === null &&
        T.findWindow('Spesa') === again);
    await T.sleep(6500);
    check('after undo the window does not close by itself', T.findWindow('Spesa') === again);

    await T.action('trash', {window: again});
    await T.waitFor('the trashed note to close', () => !T.findWindow('Spesa'));
    // The app quits with its last window: start it again to see the list.
    await T.waitFor('the app to quit', () => T.windows().length === 0);
    app = T.launchApp();
    list = await T.waitWindow('Puntina');
    await T.focus(list);
    await T.screenshot(name('9-list-with-trash'));
    const frame = list.get_frame_rect();
    await T.click(frame.x + frame.width / 2, frame.y + frame.height - 24);
    await T.sleep(500);
    await T.screenshot(name('10-trash'));

    // Restoring puts it back on screen, where it was.
    await T.action('restore-note', {window: list, target: new GLib.Variant('x', 1)});
    await T.waitWindow('Spesa');
    check('restoring puts the note back on screen', true);
    await T.action('trash-note', {window: list, target: new GLib.Variant('x', 2)});
    await T.focus(list);
    await T.action('empty-trash', {window: list});
    await T.screenshot(name('11-confirm'));
    await T.press(KEY.KEY_Escape);
    await T.sleep(300);
    check('emptying the trash asks first', (await T.query('SELECT count(*) FROM note'))[0][0] === 2);

    await T.action('preferences');
    await T.sleep(500);
    await T.screenshot(name('12-preferences'));
    app.force_exit();
});
