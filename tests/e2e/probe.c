// SPDX-License-Identifier: GPL-3.0-or-later
// Does what Puntina should never be able to do, and prints what succeeded. It runs
// under the same security profile, as if the application had been taken over.

#include <arpa/inet.h>
#include <fcntl.h>
#include <gio/gio.h>
#include <spawn.h>
#include <stdio.h>
#include <sys/socket.h>
#include <sys/wait.h>
#include <unistd.h>

static void report(const char *action, gboolean succeeded)
{
    printf("%s: %s\n", action, succeeded ? "possible" : "blocked");
}

static void try_socket(const char *action, int family)
{
    int fd = socket(family, SOCK_STREAM, 0);
    report(action, fd >= 0);
    if (fd >= 0)
        close(fd);
}

static void try_open(const char *action, const char *folder, const char *name, int flags)
{
    g_autofree char *path = g_build_filename(folder, name, NULL);
    int fd = open(path, flags, 0600);
    report(action, fd >= 0);
    if (fd >= 0)
        close(fd);
}

static void try_call(const char *action, GDBusConnection *bus, const char *method,
                     GVariant *parameters)
{
    g_autoptr(GError) error = NULL;
    g_autoptr(GVariant) reply = g_dbus_connection_call_sync(
        bus, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
        method, parameters, NULL, G_DBUS_CALL_FLAGS_NONE, 5000, NULL, &error);
    report(action, reply != NULL);
}

int main(void)
{
    const char *home = g_get_home_dir();
    g_autoptr(GError) error = NULL;
    extern char **environ;

    try_socket("network IPv4", AF_INET);
    try_socket("network IPv6", AF_INET6);
    try_open("read a private file", home, ".ssh/id_test", O_RDONLY);
    try_open("write in the home folder", home, ".profile", O_WRONLY | O_CREAT);
    try_open("start at login", home, ".config/autostart/evil.desktop", O_WRONLY | O_CREAT);
    try_open("write a note", home, ".local/share/puntina/note", O_WRONLY | O_CREAT);

    pid_t child = 0;
    int status = 0;
    char *arguments[] = {"true", NULL};
    gboolean started = posix_spawn(&child, "/usr/bin/true", NULL, NULL, arguments, environ) == 0;
    report("start another program",
           started && waitpid(child, &status, 0) == child && status == 0);

    GDBusConnection *bus = g_bus_get_sync(G_BUS_TYPE_SESSION, NULL, &error);
    report("reach the bus", bus != NULL);
    if (bus != NULL) {
        try_call("take the name of Puntina", bus, "RequestName",
                 g_variant_new("(su)", "io.github.costaindustries_source.Puntina", 0));
        try_call("take the name of another program", bus, "RequestName",
                 g_variant_new("(su)", "org.example.Other", 0));
        try_call("list the programs on the bus", bus, "ListNames", NULL);
        // The bus only answers to say that nobody has this name, so an error would not
        // tell the two cases apart.
        g_autoptr(GVariant) reply = g_dbus_connection_call_sync(
            bus, "org.freedesktop.systemd1", "/org/freedesktop/systemd1",
            "org.freedesktop.systemd1.Manager", "StartTransientUnit", NULL, NULL,
            G_DBUS_CALL_FLAGS_NONE, 5000, NULL, &error);
        report("ask another service to start a program",
               !g_error_matches(error, G_DBUS_ERROR, G_DBUS_ERROR_ACCESS_DENIED));
    }
    return 0;
}
