// SPDX-License-Identifier: GPL-3.0-or-later
//
// On Wayland only the compositor can keep a window above the others or choose its
// position. This extension does it for the notes of Puntina, and listens for the
// global shortcut that creates one. It stores no data: the application does.

import GioUnix from 'gi://GioUnix';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';

import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {APP_ID, NotePlacer} from './placer.js';

const SHORTCUT = 'new-note-shortcut';

export default class PuntinaExtension extends Extension {
    enable() {
        this._placer = new NotePlacer();
        // The settings belong to the application, which lets the user change them.
        this._settings = this.getSettings(APP_ID);
        Main.wm.addKeybinding(SHORTCUT, this._settings,
            Meta.KeyBindingFlags.IGNORE_AUTOREPEAT,
            Shell.ActionMode.NORMAL | Shell.ActionMode.OVERVIEW,
            () => this._newNote());
    }

    disable() {
        // The placer comes first: it exists even if the settings were not found.
        this._placer.destroy();
        this._placer = null;
        if (this._settings)
            Main.wm.removeKeybinding(SHORTCUT);
        this._settings = null;
    }

    _newNote() {
        const app = GioUnix.DesktopAppInfo.new(`${APP_ID}.desktop`);
        if (!app) {
            console.warn('Puntina: the application is not installed');
            return;
        }
        Main.overview.hide();
        // Starts the application if needed, and allows it to take the focus.
        app.launch_action('new-note', global.create_app_launch_context(0, -1));
    }
}
