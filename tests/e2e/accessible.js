// SPDX-License-Identifier: GPL-3.0-or-later
// What a screen reader finds: it asks for it on the accessibility bus.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import * as T from './harness.js';

export const METRICS = {};
const {check} = T;
const ACCESSIBLE = 'org.a11y.atspi.Accessible';
const ROLE_TOGGLE_BUTTON = 62;

function call(bus, name, path, iface, method, parameters = null) {
    return bus.call(name, path, iface, method, parameters, null,
        Gio.DBusCallFlags.NONE, 3000, null).then(reply => reply.recursiveUnpack());
}

/** Lists everything inside an object, as a screen reader does. */
async function explore(bus, [name, path], found = []) {
    const [text] = await call(bus, name, path, 'org.freedesktop.DBus.Properties', 'Get',
        new GLib.Variant('(ss)', [ACCESSIBLE, 'Name']));
    const [role] = await call(bus, name, path, ACCESSIBLE, 'GetRole');
    found.push({name, path, text, role});
    const [children] = await call(bus, name, path, ACCESSIBLE, 'GetChildren');
    for (const child of children)
        // eslint-disable-next-line no-await-in-loop
        await explore(bus, child, found);
    return found;
}

export const run = T.scenario(async () => {
    await T.setExtensionEnabled(true);
    const [address] = await call(Gio.DBus.session, 'org.a11y.Bus', '/org/a11y/bus',
        'org.a11y.Bus', 'GetAddress');
    // Tells applications that a screen reader is running.
    await call(Gio.DBus.session, 'org.a11y.Bus', '/org/a11y/bus',
        'org.freedesktop.DBus.Properties', 'Set',
        new GLib.Variant('(ssv)', ['org.a11y.Status', 'ScreenReaderEnabled',
            new GLib.Variant('b', true)]));
    const bus = await new Promise((resolve, reject) => {
        Gio.DBusConnection.new_for_address(address,
            Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT |
            Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION, null, null,
            (_, result) => {
                try {
                    resolve(Gio.DBusConnection.new_for_address_finish(result));
                } catch (e) {
                    reject(e);
                }
            });
    });

    const app = T.launchApp();
    await T.waitWindow('Puntina');
    await T.action('new-note');
    const note = await T.waitFor('a new note',
        () => T.windows().find(w => w.get_title() !== 'Puntina'));
    await T.focus(note);
    await T.type('dentista');
    await T.sleep(1000);

    const [applications] = await call(bus, 'org.a11y.atspi.Registry',
        '/org/a11y/atspi/accessible/root', ACCESSIBLE, 'GetChildren');
    let found = [];
    for (const application of applications) {
        // eslint-disable-next-line no-await-in-loop
        const [pid] = await call(bus, 'org.freedesktop.DBus', '/org/freedesktop/DBus',
            'org.freedesktop.DBus', 'GetConnectionUnixProcessID',
            new GLib.Variant('(s)', [application[0]]));
        if (`${pid}` === app.get_identifier())
            // eslint-disable-next-line no-await-in-loop
            found = await explore(bus, application);
    }
    // The accessibility bus asks this now and then, to know who is still there.
    check('the application answers when called', found.length > 0 &&
        await call(bus, found[0].name, '/', 'org.freedesktop.DBus.Peer', 'Ping')
            .then(() => true, () => false));
    check('a screen reader finds the application', found.length > 0, `${found.length} objects`);
    check('and its windows by name', found.some(item => item.text === 'dentista') &&
        found.some(item => item.text === 'Puntina'));
    const nameless = found.filter(item => item.role === ROLE_TOGGLE_BUTTON && !item.text);
    check('and no button without a name', nameless.length === 0, JSON.stringify(nameless));
    let text = '';
    for (const item of found) {
        // eslint-disable-next-line no-await-in-loop
        [text] = await call(bus, item.name, item.path, 'org.a11y.atspi.Text', 'GetText',
            new GLib.Variant('(ii)', [0, -1])).catch(() => ['']);
        if (text === 'dentista')
            break;
    }
    check('and reads the text of the note', text === 'dentista');
    print(found.map(item => `${item.role}:${item.text}`).join(' | '));
    await T.action('quit');
    await app.wait_async(null);
});
