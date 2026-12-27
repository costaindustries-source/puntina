// SPDX-License-Identifier: GPL-3.0-or-later
// Second session, in a new GNOME Shell process: everything must come back.

import GLib from 'gi://GLib';
import * as Scripting from 'resource:///org/gnome/shell/ui/scripting.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as T from './harness.js';

export const METRICS = {};

export async function run() {
    await T.leaveOverview();

    const [, bytes] = GLib.file_get_contents(
        `${GLib.getenv('PUNTINA_APP_DATA')}/puntina-prototype/state.json`);
    const saved = JSON.parse(new TextDecoder().decode(bytes)).a;

    const app = T.launchApp('a');
    const a = await T.waitNote('a');
    await Scripting.sleep(1000);
    T.check('a new session restores the position',
        T.position(a) === `${saved.x},${saved.y}`,
        `${T.position(a)}, expected ${saved.x},${saved.y}`);
    T.check('a new session restores the pin', a.is_above() && a.is_on_all_workspaces());
    await T.screenshot('2-restored');

    const uuid = 'puntina-prototype@costaindustries-source.github.io';
    Main.extensionManager.disableExtension(uuid);
    await Scripting.sleep(500);
    T.check('disabling the extension releases the note, the app keeps running',
        !a.is_above() && T.findNote('a') === a);
    Main.extensionManager.enableExtension(uuid);
    await Scripting.sleep(1000);
    T.check('enabling it again pins the note that is already open', a.is_above());

    // The impostor claims the same application ID and the same window path as
    // the pinned note, but runs in another process: it must not be obeyed.
    const impostor = T.launchImpostor('fake');
    const fake = await T.waitNote('fake');
    await Scripting.sleep(1000);
    T.check('an impostor window makes the same claims as the real note',
        fake.get_gtk_application_id() === T.APP_ID &&
        fake.get_gtk_window_object_path() === a.get_gtk_window_object_path());
    T.check('the impostor window is not pinned', !fake.is_above() && a.is_above());

    impostor.force_exit();
    app.force_exit();
    T.finishChecks('session 2');
}
