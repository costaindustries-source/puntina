#!/usr/bin/env -S gjs -m
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Throwaway prototype of the Puntina application.
//
// It only exists to prove the riskiest part of the architecture: an ordinary
// GTK 4 application that owns the placement data, and a GNOME Shell extension
// that applies it. The real application will be written in Rust.
//
// Usage: puntina-prototype.js [NOTE_ID...]   (default: "a")

import GLib from 'gi://GLib';
import Gio from 'gi://Gio';
import Gtk from 'gi://Gtk?version=4.0';
import Adw from 'gi://Adw?version=1';
import {programArgs} from 'system';

const APP_ID = 'io.github.costaindustries_source.Puntina';
const PLACEMENT_PATH = '/io/github/costaindustries_source/Puntina/Placement';
const PLACEMENT_XML = `
<node>
  <interface name="${APP_ID}.Placement1">
    <method name="GetPlacement">
      <arg type="s" direction="in" name="window_path"/>
      <arg type="a{sv}" direction="out" name="placement"/>
    </method>
    <method name="SavePosition">
      <arg type="s" direction="in" name="window_path"/>
      <arg type="i" direction="in" name="x"/>
      <arg type="i" direction="in" name="y"/>
    </method>
    <signal name="PlacementChanged">
      <arg type="s" name="window_path"/>
    </signal>
  </interface>
</node>`;

const STATE_FILE = GLib.build_filenamev(
    [GLib.get_user_data_dir(), 'puntina-prototype', 'state.json']);

/** Placement of every note, stored as JSON. The real one will use SQLite. */
class Store {
    constructor() {
        this._notes = {};
        if (GLib.file_test(STATE_FILE, GLib.FileTest.EXISTS)) {
            const [, bytes] = GLib.file_get_contents(STATE_FILE);
            this._notes = JSON.parse(new TextDecoder().decode(bytes));
        }
    }

    get(id) {
        return this._notes[id] ?? {pinned: false};
    }

    update(id, change) {
        this._notes[id] = {...this.get(id), ...change};
        GLib.mkdir_with_parents(GLib.path_get_dirname(STATE_FILE), 0o700);
        GLib.file_set_contents_full(STATE_FILE,
            new TextEncoder().encode(JSON.stringify(this._notes, null, 2)),
            GLib.FileSetContentsFlags.CONSISTENT, 0o600);
    }
}

class PlacementService {
    constructor(app, store) {
        this._app = app;
        this._store = store;
        this._impl = Gio.DBusExportedObject.wrapJSObject(PLACEMENT_XML, this);
    }

    export(connection) {
        this._impl.export(connection, PLACEMENT_PATH);
    }

    notifyChanged(windowPath) {
        this._impl.emit_signal('PlacementChanged',
            new GLib.Variant('(s)', [windowPath]));
    }

    _noteIdFor(windowPath) {
        // GtkApplicationWindow is exported on D-Bus as <app path>/window/<id>.
        const windowId = Number(windowPath.split('/').pop());
        const window = this._app.get_window_by_id(windowId);
        if (!window?.noteId)
            throw new Error(`No note for window ${windowPath}`);
        return window.noteId;
    }

    GetPlacement(windowPath) {
        const {pinned, x, y} = this._store.get(this._noteIdFor(windowPath));
        const placement = {pinned: new GLib.Variant('b', pinned)};
        if (Number.isInteger(x) && Number.isInteger(y)) {
            placement.x = new GLib.Variant('i', x);
            placement.y = new GLib.Variant('i', y);
        }
        return placement;
    }

    SavePosition(windowPath, x, y) {
        this._store.update(this._noteIdFor(windowPath), {x, y});
    }
}

const app = new Adw.Application({
    application_id: APP_ID,
    // Lets the tests start a second process that claims the same identity.
    flags: GLib.getenv('PUNTINA_TEST_IMPOSTOR')
        ? Gio.ApplicationFlags.NON_UNIQUE : Gio.ApplicationFlags.DEFAULT_FLAGS,
});
const store = new Store();
const service = new PlacementService(app, store);

function createNote(noteId) {
    const window = new Adw.ApplicationWindow({
        application: app,
        title: `Puntina ${noteId}`,
        default_width: 280,
        default_height: 240,
    });
    window.noteId = noteId;

    const pinned = store.get(noteId).pinned;
    window.add_action(Gio.SimpleAction.new_stateful(
        'pinned', null, new GLib.Variant('b', pinned)));
    window.lookup_action('pinned').connect('change-state', (action, value) => {
        action.set_state(value);
        store.update(noteId, {pinned: value.deepUnpack()});
        service.notifyChanged(
            `${app.get_dbus_object_path()}/window/${window.get_id()}`);
    });

    const header = new Adw.HeaderBar();
    header.pack_start(new Gtk.ToggleButton({
        icon_name: 'view-pin-symbolic',
        tooltip_text: 'Keep above other windows',
        action_name: 'win.pinned',
    }));
    const view = new Adw.ToolbarView({
        content: new Gtk.TextView({
            top_margin: 12, bottom_margin: 12, left_margin: 12, right_margin: 12,
            wrap_mode: Gtk.WrapMode.WORD_CHAR,
        }),
    });
    view.add_top_bar(header);
    window.set_content(view);
    window.present();
}

app.connect('startup', () => service.export(app.get_dbus_connection()));
app.connect('activate', () => {
    for (const noteId of programArgs.length ? programArgs : ['a'])
        createNote(noteId);
});
await app.runAsync(null);
