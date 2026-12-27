// SPDX-License-Identifier: GPL-3.0-or-later
// The services of a real desktop that GTK uses on its own. Here they only pretend, but
// the messages are real: the security profile has to let them through.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';
import * as T from './harness.js';

export const METRICS = {};
const {check} = T;
const APPEARANCE = 'org.freedesktop.appearance';
const DARK = 1, LIGHT = 2;

Gio._promisify(Shell.Screenshot.prototype, 'pick_color');

const PORTAL = `<node>
<interface name="org.freedesktop.portal.Settings">
  <method name="ReadAll"><arg type="as" direction="in"/><arg type="a{sa{sv}}" direction="out"/></method>
  <method name="Read"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="v" direction="out"/></method>
  <method name="ReadOne"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="v" direction="out"/></method>
  <signal name="SettingChanged"><arg type="s"/><arg type="s"/><arg type="v"/></signal>
  <property name="version" type="u" access="read"/>
</interface>
<interface name="org.freedesktop.host.portal.Registry">
  <method name="Register"><arg type="s" direction="in"/><arg type="a{sv}" direction="in"/></method>
  <property name="version" type="u" access="read"/>
</interface>
<interface name="org.freedesktop.portal.Inhibit">
  <method name="CreateMonitor"><arg type="s" direction="in"/><arg type="a{sv}" direction="in"/><arg type="o" direction="out"/></method>
  <property name="version" type="u" access="read"/>
</interface>
</node>`;
const MOUNTS = `<node><interface name="org.gtk.vfs.MountTracker">
  <method name="ListMountableInfo"><arg type="a(ssasib)" direction="out"/></method>
</interface></node>`;

const called = new Set();
let colorScheme = DARK;

const portal = {
    version: 2,
    ReadAll() {
        called.add('ReadAll');
        return {[APPEARANCE]: {'color-scheme': new GLib.Variant('u', colorScheme)}};
    },
    ReadAsync([group, key], invocation) {
        this._answer('Read', group, key, invocation,
            value => new GLib.Variant('v', value));
    },
    ReadOneAsync([group, key], invocation) {
        this._answer('ReadOne', group, key, invocation, value => value);
    },
    _answer(method, group, key, invocation, wrap) {
        called.add(method);
        if (group === APPEARANCE && key === 'color-scheme') {
            invocation.return_value(new GLib.Variant('(v)',
                [wrap(new GLib.Variant('u', colorScheme))]));
        } else {
            invocation.return_dbus_error('org.freedesktop.portal.Error.NotFound', key);
        }
    },
    Register(id) {
        called.add(`Register ${id}`);
    },
    CreateMonitor() {
        called.add('CreateMonitor');
        return '/org/freedesktop/portal/desktop/request/1/puntina';
    },
};
const mounts = {
    ListMountableInfo() {
        called.add('ListMountableInfo');
        return [];
    },
};

/** Exports every interface of the description, with the same object behind. */
function offer(name, path, description, object) {
    const interfaces = Gio.DBusNodeInfo.new_for_xml(description).interfaces.map(info => {
        const exported = Gio.DBusExportedObject.wrapJSObject(info, object);
        exported.export(Gio.DBus.session, path);
        return exported;
    });
    return new Promise(resolve => Gio.DBus.session.own_name(name,
        Gio.BusNameOwnerFlags.NONE, () => resolve(interfaces), null));
}

async function isDark(window) {
    const {x, y, width, height} = window.get_frame_rect();
    const [color] = await new Shell.Screenshot().pick_color(x + width / 2, y + height - 30);
    return color.red + color.green + color.blue < 3 * 128;
}

export const run = T.scenario(async () => {
    const [settings] = await offer('org.freedesktop.portal.Desktop',
        '/org/freedesktop/portal/desktop', PORTAL, portal);
    await offer('org.gtk.vfs.Daemon', '/org/gtk/vfs/mounttracker', MOUNTS, mounts);

    const app = T.launchApp();
    const list = await T.waitWindow('Puntina');
    // Without these the profile would not be put to the test.
    const missing = ['ReadAll', 'Read', 'CreateMonitor', 'ListMountableInfo',
        'Register io.github.costaindustries_source.Puntina'].filter(name => !called.has(name));
    check('it uses the services of the desktop', missing.length === 0,
        `missing: ${missing.join(', ') || 'none'}`);
    check('and follows the dark style', await isDark(list));
    colorScheme = LIGHT;
    settings.emit_signal('SettingChanged', new GLib.Variant('(ssv)',
        [APPEARANCE, 'color-scheme', new GLib.Variant('u', LIGHT)]));
    // How long it takes depends on how busy the computer is.
    const start = GLib.get_monotonic_time();
    let dark = true;
    while (dark && GLib.get_monotonic_time() - start < 15e6) {
        // eslint-disable-next-line no-await-in-loop
        await T.sleep(200);
        // eslint-disable-next-line no-await-in-loop
        dark = await isDark(list);
    }
    check('and its changes, while it is open', !dark,
        `after ${Math.round((GLib.get_monotonic_time() - start) / 1000)} ms`);
    await T.action('quit');
    await app.wait_async(null);
});
