// SPDX-License-Identifier: GPL-3.0-or-later
//
// Puts each note where the application says, and reports where the user moves it.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import * as Monitors from './monitors.js';

export const APP_ID = 'io.github.costaindustries_source.Puntina';
const PATH = '/io/github/costaindustries_source/Puntina/Placement';
const INTERFACE = `${APP_ID}.Placement1`;

/** How long a note must stand still before its position is saved. */
const SAVE_DELAY_MS = 300;
/** How long to wait after a monitor appears or disappears: others often follow. */
const SETTLE_DELAY_MS = 500;
/** How much of a note must stay on its monitor, so that it can be dragged back. */
const REACHABLE = 48;

Gio._promisify(Gio.DBusConnection.prototype, 'call');

export class NotePlacer {
    constructor() {
        this._cancellable = new Gio.Cancellable();
        // From each window to its note. A note has:
        // - path: the D-Bus path of the window, which names it in the application;
        // - home: the monitor and the position chosen by the user, or null;
        // - placed: where the window was after we last moved it or saved it;
        // - pinned, saveId.
        this._notes = new Map();
        // The active window of the application, if it is not a note.
        this._active = null;
        this._settleId = 0;

        global.display.connectObject(
            'window-created', (_display, window) => this._watch(window),
            'notify::focus-window', () => this._onFocusChanged(),
            this);
        global.backend.get_monitor_manager().connectObject('monitors-changed',
            () => this._onMonitorsChanged(), this);
        this._changedId = Gio.DBus.session.signal_subscribe(
            APP_ID, INTERFACE, 'PlacementChanged', PATH, null, Gio.DBusSignalFlags.NONE,
            (_c, _s, _p, _i, _n, parameters) => this._onChanged(parameters.deepUnpack()[0]));

        for (const window of global.display.list_all_windows())
            this._watch(window);
        this._onFocusChanged();
    }

    destroy() {
        this._cancellable.cancel();
        Gio.DBus.session.signal_unsubscribe(this._changedId);
        global.display.disconnectObject(this);
        global.backend.get_monitor_manager().disconnectObject(this);
        if (this._settleId)
            GLib.source_remove(this._settleId);

        for (const window of global.display.list_all_windows())
            window.disconnectObject(this);
        for (const [window, note] of this._notes) {
            // GNOME turns extensions off when the screen locks: do not lose a move.
            if (note.saveId)
                this._save(window, note);
            this._cancelSave(note);
            this._setPinned(window, note, false);
        }
        this._notes.clear();
        this._active?.unmake_above();
        this._active = null;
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
            this._cancelSave(note);
        this._notes.delete(window);
        if (this._active === window)
            this._active = null;
        window.disconnectObject(this);
    }

    async _adopt(window) {
        const path = window.get_gtk_window_object_path();
        if (!path || this._notes.has(window) || window.get_gtk_application_id() !== APP_ID)
            return;

        const note = {path, home: null, placed: null, pinned: false, saveId: 0};
        this._notes.set(window, note);
        try {
            if (!await this._isOwnedByApp(window)) {
                console.warn(`Puntina: ignoring a window that claims to be ${APP_ID}`);
                this._notes.delete(window);
                return;
            }
            const {pinned, monitor, x, y} = await this._getPlacement(note);
            if (pinned === undefined) {
                // Another window of the application, such as the list of notes.
                this._notes.delete(window);
                this._onFocusChanged();
                return;
            }
            if (monitor !== undefined)
                note.home = {monitor, x, y};
            await this._whenShown(window);
            if (!this._notes.has(window))
                return;

            this._setPinned(window, note, pinned);
            window.connectObject('position-changed',
                () => this._queueSave(window, note), this);
            if (note.home)
                this._place(window, note);
            else
                this._queueSave(window, note);
        } catch (e) {
            this._notes.delete(window);
            this._logError(e);
        }
    }

    /**
     * The application ID is chosen by the client, so any program could claim it.
     * The process ID comes from the Wayland socket: compare it with the process
     * that really owns the name of the application on the session bus.
     */
    async _isOwnedByApp(window) {
        const reply = await Gio.DBus.session.call(
            'org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus',
            'GetConnectionUnixProcessID', new GLib.Variant('(s)', [APP_ID]),
            new GLib.VariantType('(u)'), Gio.DBusCallFlags.NONE, -1, this._cancellable);
        return reply.deepUnpack()[0] === window.get_pid();
    }

    async _getPlacement(note) {
        const reply = await Gio.DBus.session.call(
            APP_ID, PATH, INTERFACE, 'GetPlacement', new GLib.Variant('(s)', [note.path]),
            new GLib.VariantType('(a{sv})'), Gio.DBusCallFlags.NO_AUTO_START, -1,
            this._cancellable);
        return reply.recursiveUnpack()[0];
    }

    /** A Wayland window has no size, and cannot be moved, before its first frame. */
    _whenShown(window) {
        const {width, height} = window.get_frame_rect();
        if (width > 0 && height > 0)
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

    /**
     * Notes would cover the other windows of the application, such as the list and
     * the preferences: each of them stays above as long as the user is using it.
     */
    async _onFocusChanged() {
        // A dialog keeps the window it belongs to above, too.
        const activeRoot = () => global.display.focus_window?.find_root_ancestor() ?? null;
        const window = activeRoot();
        if (window === this._active)
            return;
        this._active?.unmake_above();
        this._active = null;
        const isCandidate = () => window === activeRoot() &&
            window?.get_wm_class() === APP_ID && !this._notes.has(window);
        try {
            if (isCandidate() && await this._isOwnedByApp(window) && isCandidate()) {
                window.make_above();
                this._active = window;
            }
        } catch (e) {
            this._logError(e);
        }
    }

    async _onChanged(path) {
        for (const [window, note] of this._notes) {
            if (note.path !== path)
                continue;
            try {
                // eslint-disable-next-line no-await-in-loop
                const {pinned} = await this._getPlacement(note);
                if (pinned !== undefined && this._notes.has(window))
                    this._setPinned(window, note, pinned);
            } catch (e) {
                this._logError(e);
            }
        }
    }

    /**
     * When a monitor goes away GNOME moves its windows to another one. That is not
     * a choice of the user, so it is not saved: when the monitor is back, the notes
     * go back too.
     */
    _onMonitorsChanged() {
        for (const note of this._notes.values())
            this._cancelSave(note);
        if (this._settleId)
            GLib.source_remove(this._settleId);
        this._settleId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, SETTLE_DELAY_MS, () => {
            this._settleId = 0;
            for (const [window, note] of this._notes) {
                if (note.home)
                    this._place(window, note);
            }
            return GLib.SOURCE_REMOVE;
        });
    }

    /** Moves a note home or, if its monitor is not there, to the primary one. */
    _place(window, note) {
        if (!isFloating(window))
            return;
        const {monitor, x, y} = note.home;
        const index = Monitors.indexOf(monitor);
        const isHome = index >= 0;
        const target = isHome ? index : Main.layoutManager.primaryIndex;
        const origin = global.display.get_monitor_geometry(target);
        const area = window.get_work_area_for_monitor(target);
        const {width, height} = window.get_frame_rect();
        // At home a note may stick out, if the user left it so. Elsewhere it must fit.
        const visibleWidth = isHome ? REACHABLE : width;
        const visibleHeight = isHome ? REACHABLE : height;
        window.move_frame(true,
            clamp(origin.x + x, area.x + visibleWidth - width,
                area.x + area.width - visibleWidth),
            // The top is where a note is dragged from: it never goes out.
            clamp(origin.y + y, area.y, area.y + area.height - visibleHeight));
        this._cancelSave(note);
        note.placed = positionOf(window);
    }

    _queueSave(window, note) {
        this._cancelSave(note);
        // The monitors are changing: the notes are about to be placed again.
        if (this._settleId)
            return;
        note.saveId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, SAVE_DELAY_MS, () => {
            note.saveId = 0;
            this._save(window, note);
            return GLib.SOURCE_REMOVE;
        });
    }

    _cancelSave(note) {
        if (note.saveId)
            GLib.source_remove(note.saveId);
        note.saveId = 0;
    }

    _save(window, note) {
        const now = positionOf(window);
        if (!isFloating(window) || (now.x === note.placed?.x && now.y === note.placed?.y))
            return;
        const index = window.get_monitor();
        const monitor = Monitors.nameOf(index);
        if (monitor === null)
            return;
        const origin = global.display.get_monitor_geometry(index);
        note.placed = now;
        note.home = {monitor, x: now.x - origin.x, y: now.y - origin.y};
        // Not cancellable: it is also used for the last save, before the end.
        Gio.DBus.session.call(
            APP_ID, PATH, INTERFACE, 'SavePosition',
            new GLib.Variant('(ssii)', [note.path, monitor, note.home.x, note.home.y]),
            null, Gio.DBusCallFlags.NO_AUTO_START, -1, null)
            .catch(e => this._logError(e));
    }

    _logError(e) {
        if (!e.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.CANCELLED))
            console.error('Puntina:', e);
    }
}

/** Whether the position of a window is the one the user gave it. */
function isFloating(window) {
    return window.get_maximize_flags() === 0 && !window.is_fullscreen();
}

function positionOf(window) {
    const {x, y} = window.get_frame_rect();
    return {x, y};
}

/** If there is not enough room, `min` wins. */
function clamp(value, min, max) {
    return Math.max(min, Math.min(value, max));
}
