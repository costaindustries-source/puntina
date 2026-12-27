// SPDX-License-Identifier: GPL-3.0-or-later
// First session: pin a note, move it with the mouse, close and reopen the app.

import * as Scripting from 'resource:///org/gnome/shell/ui/scripting.js';
import * as T from './harness.js';

export const METRICS = {};

export async function run() {
    await T.leaveOverview();

    let app = T.launchApp('a', 'b');
    const a = await T.waitNote('a');
    const b = await T.waitNote('b');
    await Scripting.sleep(1000);
    T.check('a new note is not pinned', !a.is_above() && !a.is_on_all_workspaces());

    T.activateAction(1, 'pinned');
    await T.waitFor('note a to be pinned', () => a.is_above());
    T.check('pinning keeps the note above', a.is_above());
    T.check('pinning shows it on every workspace', a.is_on_all_workspaces());
    T.check('the other note is untouched', !b.is_above() && !b.is_on_all_workspaces());

    const before = a.get_frame_rect();
    await T.drag(before.x + 90, before.y + 20, before.x + 90 + 300, before.y + 20 + 130);
    const moved = T.position(a);
    T.check('the mouse can move the note', moved !== `${before.x},${before.y}`,
        `${before.x},${before.y} -> ${moved}`);

    await Scripting.createTestWindow({width: 1000, height: 600});
    await Scripting.waitTestWindows();
    const cover = await T.waitFor('covering window', () =>
        global.display.list_all_windows().find(w =>
            !w.get_title()?.startsWith('Puntina') && w.get_frame_rect().width > 500));
    cover.activate(global.get_current_time());
    await Scripting.sleep(500);
    T.check('the pinned note stays above an active window',
        T.isTopmost(a) && global.display.focus_window === cover);
    await T.screenshot('1-pinned-over-active-window');

    const {workspaceManager} = global;
    const second = workspaceManager.get_n_workspaces() > 1
        ? workspaceManager.get_workspace_by_index(1)
        : workspaceManager.append_new_workspace(false, global.get_current_time());
    second.activate(global.get_current_time());
    await Scripting.sleep(500);
    T.check('the pinned note follows to another workspace',
        a.located_on_workspace(second) && !b.located_on_workspace(second));
    workspaceManager.get_workspace_by_index(0).activate(global.get_current_time());

    app.force_exit();
    await T.waitFor('the app to exit', () => !T.findNote('a'));
    app = T.launchApp('a', 'b');
    const reopened = await T.waitNote('a');
    await Scripting.sleep(1000);
    T.check('reopening the app restores the position',
        T.position(reopened) === moved, `${T.position(reopened)}, expected ${moved}`);
    T.check('reopening the app restores the pin', reopened.is_above());

    T.activateAction(1, 'pinned');
    await T.waitFor('note a to be unpinned', () => !reopened.is_above());
    T.check('unpinning releases the note', !reopened.is_on_all_workspaces());
    T.activateAction(1, 'pinned');
    await T.waitFor('note a to be pinned again', () => reopened.is_above());

    app.force_exit();
    await Scripting.destroyTestWindows();
    T.finishChecks('session 1');
}
