#!/usr/bin/env -S gjs -m
// SPDX-License-Identifier: GPL-3.0-or-later
// Another program that claims to be Puntina, down to the D-Bus path of its window.

import Adw from 'gi://Adw?version=1';
import Gio from 'gi://Gio';

const app = new Adw.Application({
    application_id: 'io.github.costaindustries_source.Puntina',
    // Does not ask for the name on D-Bus, which already belongs to the real one.
    flags: Gio.ApplicationFlags.NON_UNIQUE,
});
app.connect('activate', () => new Adw.ApplicationWindow({
    application: app,
    title: 'Impostor',
    default_width: 300,
    default_height: 200,
}).present());
await app.runAsync(null);
