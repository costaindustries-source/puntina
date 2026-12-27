// SPDX-License-Identifier: GPL-3.0-or-later
//
// Names for monitors that survive unplugging, reordering and new sessions.

/**
 * Every connected monitor: its name and its index in GNOME Shell.
 *
 * A name is "vendor:product:serial@connector". The part before the connector
 * describes the device, wherever it is plugged in.
 */
function connected() {
    const manager = global.backend.get_monitor_manager();
    return manager.get_monitors()
        .filter(monitor => monitor.is_active())
        .map(monitor => {
            const connector = monitor.get_connector();
            const device = [monitor.get_vendor(), monitor.get_product(), monitor.get_serial()]
                .map(part => part ?? '').join(':');
            return {
                device,
                name: `${device}@${connector}`,
                index: manager.get_monitor_for_connector(connector),
            };
        })
        .filter(monitor => monitor.index >= 0);
}

/** The name of the monitor with an index, or `null`. */
export function nameOf(index) {
    return connected().find(monitor => monitor.index === index)?.name ?? null;
}

/** The index of the monitor with a name, or -1 if it is not connected. */
export function indexOf(name) {
    const monitors = connected();
    const exact = monitors.find(monitor => monitor.name === name);
    if (exact)
        return exact.index;
    // The same device on another connector, unless there are two that look the same.
    const device = name.slice(0, name.lastIndexOf('@'));
    const similar = monitors.filter(monitor => monitor.device === device);
    return similar.length === 1 ? similar[0].index : -1;
}
