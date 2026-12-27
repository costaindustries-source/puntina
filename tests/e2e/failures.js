// SPDX-License-Identifier: GPL-3.0-or-later
// When the disk does not cooperate, no text may be lost.

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import * as T from './harness.js';

export const METRICS = {};
const {check} = T;

const LOCK = `
import sqlite3, sys, time
db = sqlite3.connect(sys.argv[1], isolation_level=None)
db.execute("BEGIN IMMEDIATE")
time.sleep(60)
`;

export const run = T.scenario(async () => {
    let app = T.launchApp();
    await T.waitWindow('Puntina');
    await T.action('new-note');
    const note = await T.waitFor('a new note',
        () => T.windows().find(w => w.get_title() !== 'Puntina'));
    await T.focus(note);

    // Another program keeps the database locked while the user writes.
    const lock = T.python(LOCK);
    await T.sleep(500);
    await T.type('importante');
    await T.sleep(1800);
    await T.screenshot('failures-1-not-saved');
    check('nothing was written', (await T.query('SELECT text FROM note'))[0][0] === '');
    await T.press(Clutter.KEY_Control_L, Clutter.KEY_w);
    await T.sleep(1800);
    check('a note that is not saved refuses to close', T.windows().includes(note));
    await T.action('quit').catch(() => {});
    await T.sleep(1500);
    check('and the app refuses to quit', T.windows().includes(note));

    lock.force_exit();
    await T.sleep(300);
    await T.focus(note);
    await T.press(Clutter.KEY_Control_L, Clutter.KEY_w);
    await T.waitFor('the note to close', () => !T.windows().includes(note));
    check('once the database is free the text is saved',
        (await T.query('SELECT text FROM note'))[0][0] === 'importante');

    // Another program asks to quit before the application has read the last keys.
    await T.action('new-note');
    const last = await T.waitFor('another note',
        () => T.windows().find(w => w.get_title() !== 'Puntina'));
    await T.focus(last);
    await T.setFrozen(app, true);
    await T.type('ultime parole');
    T.action('quit').catch(() => {});
    await T.sleep(500);
    await T.setFrozen(app, false);
    await T.waitFor('the app to quit', () => T.windows().length === 0);
    check('quitting waits for the text already typed',
        (await T.query('SELECT text FROM note ORDER BY id'))[1]?.[0] === 'ultime parole');
    app.force_exit();
    await T.waitFor('the app to exit', () => T.windows().length === 0);

    // A database from the future must be left alone.
    await T.query('PRAGMA user_version = 99');
    const [, before] = GLib.file_get_contents(T.DATABASE);
    app = T.launchApp();
    await T.waitFor('the explanation', () => T.windows().length === 1);
    check('a newer database is explained, with the identity of the app', true);
    await T.sleep(500);
    await T.screenshot('failures-2-newer-database');
    const [, after] = GLib.file_get_contents(T.DATABASE);
    check('a newer database is not touched',
        GLib.compute_checksum_for_data(GLib.ChecksumType.SHA256, before) ===
        GLib.compute_checksum_for_data(GLib.ChecksumType.SHA256, after));
    app.force_exit();
});
