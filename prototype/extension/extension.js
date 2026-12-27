// SPDX-License-Identifier: GPL-3.0-or-later
//
// Throwaway prototype of the Puntina companion extension.
//
// On Wayland only the compositor can keep a window above the others or choose
// its position. This extension does exactly that and nothing else: it stores
// no data and asks the application, over D-Bus, what to do with each window.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

const APP_ID = 'io.github.costaindustries_source.Puntina';
const PLACEMENT_PATH = '/io/github/costaindustries_source/Puntina/Placement';
const PLACEMENT_IFACE = `${APP_ID}.Placement1`;
const SAVE_DELAY_MS = 300;

Gio._promisify(Gio.DBusConnection.prototype, 'call');

export default class PuntinaExtension extends Extension {
    enable() {
        this._cancellable = new Gio.Cancellable();
        this._notes = new Map();

        global.display.connectObject('window-created',
            (_display, window) => this._watch(window), this);
        this._changedId = Gio.DBus.session.signal_subscribe(
            APP_ID, PLACEMENT_IFACE, 'PlacementChanged', PLACEMENT_PATH, null,
            Gio.DBusSignalFlags.NONE,
            (_c, _s, _p, _i, _n, params) => this._onChanged(params.deepUnpack()[0]));

        for (const window of global.display.list_all_windows())
            this._watch(window);
    }

    disable() {
        this._cancellable.cancel();
        this._cancellable = null;
        Gio.DBus.session.signal_unsubscribe(this._changedId);
        global.display.disconnectObject(this);

        for (const window of global.display.list_all_windows())
            window.disconnectObject(this);
        for (const [window, note] of this._notes) {
            this._clearSave(note);
            this._setPinned(window, note, false);
        }
        this._notes = null;
    }

    /** Waits until GTK has told the compositor which D-Bus object a window is. */
    _watch(window) {
        window.connectObject(
            'notify::gtk-window-object-path', () => this._adopt(window),
            'unmanaged', () => this._forget(window),
            this);
        this._adopt(window);
    }

    _forget(window) {
        const note = this._notes.get(window);
        if (note)
            this._clearSave(note);
        this._notes.delete(window);
        window.disconnectObject(this);
    }

    async _adopt(window) {
        const path = window.get_gtk_window_object_path();
        if (!path || this._notes.has(window) ||
            window.get_gtk_application_id() !== APP_ID)
            return;

        const note = {path, pinned: false, ready: false, saveId: 0};
        this._notes.set(window, note);
        try {
            if (!await this._isOwnedByApp(window)) {
                console.warn(`Puntina: ignoring a window that claims to be ${APP_ID}`);
                this._notes?.delete(window);
                return;
            }
            await this._apply(window, note, true);
        } catch (e) {
            this._notes?.delete(window);
            this._logError(e);
            return;
        }
        if (!this._notes?.has(window))
            return;
        window.connectObject('position-changed',
            () => this._queueSave(window, note), this);
        note.ready = true;
    }

    /**
     * The application ID is chosen by the client, so any program could claim it.
     * The process ID comes from the Wayland socket: compare it with the process
     * that really owns the application's name on the session bus.
     */
    async _isOwnedByApp(window) {
        const reply = await Gio.DBus.session.call(
            'org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus',
            'GetConnectionUnixProcessID', new GLib.Variant('(s)', [APP_ID]),
            new GLib.VariantType('(u)'), Gio.DBusCallFlags.NONE, -1, this._cancellable);
        return reply.deepUnpack()[0] === window.get_pid();
    }

    async _apply(window, note, restorePosition) {
        const reply = await Gio.DBus.session.call(
            APP_ID, PLACEMENT_PATH, PLACEMENT_IFACE,
            'GetPlacement', new GLib.Variant('(s)', [note.path]),
            new GLib.VariantType('(a{sv})'), Gio.DBusCallFlags.NO_AUTO_START, -1,
            this._cancellable);
        const {pinned, x, y} = reply.recursiveUnpack()[0];

        if (restorePosition && x !== undefined && y !== undefined) {
            await this._whenShown(window);
            window.move_frame(true, x, y);
        }
        this._setPinned(window, note, pinned);
    }

    /** A Wayland window has no size, and cannot be moved, before its first frame. */
    _whenShown(window) {
        const rect = window.get_frame_rect();
        if (rect.width > 0 && rect.height > 0)
            return Promise.resolve();
        return new Promise(resolve => {
            const id = window.connect('shown', () => {
                window.disconnect(id);
                resolve();
            });
        });
    }

    _setPinned(window, note, pinned) {
        if (note.pinned === pinned)
            return;
        note.pinned = pinned;
        if (pinned) {
            window.make_above();
            window.stick();
        } else {
            window.unmake_above();
            window.unstick();
        }
    }

    _onChanged(path) {
        for (const [window, note] of this._notes) {
            if (note.path === path)
                this._apply(window, note, false).catch(e => this._logError(e));
        }
    }

    _queueSave(window, note) {
        this._clearSave(note);
        note.saveId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, SAVE_DELAY_MS, () => {
            note.saveId = 0;
            const {x, y} = window.get_frame_rect();
            Gio.DBus.session.call(
                APP_ID, PLACEMENT_PATH, PLACEMENT_IFACE,
                'SavePosition', new GLib.Variant('(sii)', [note.path, x, y]),
                null, Gio.DBusCallFlags.NO_AUTO_START, -1, this._cancellable)
                .catch(e => this._logError(e));
            return GLib.SOURCE_REMOVE;
        });
    }

    _clearSave(note) {
        if (note.saveId)
            GLib.source_remove(note.saveId);
        note.saveId = 0;
    }

    _logError(e) {
        if (!e.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.CANCELLED))
            console.error('Puntina:', e);
    }
}
