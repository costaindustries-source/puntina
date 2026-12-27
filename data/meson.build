gnome.compile_schemas(depend_files: application_id + '.gschema.xml')
install_data(
  application_id + '.gschema.xml',
  install_dir: get_option('datadir') / 'glib-2.0' / 'schemas',
)

desktop_file = i18n.merge_file(
  input: application_id + '.desktop.in',
  output: application_id + '.desktop',
  type: 'desktop',
  po_dir: '../po',
  install: true,
  install_dir: get_option('datadir') / 'applications',
)
desktop_file_validate = find_program('desktop-file-validate', required: false)
if desktop_file_validate.found()
  test('desktop file', desktop_file_validate, args: desktop_file)
  test(
    'autostart file',
    desktop_file_validate,
    args: files(application_id + '.autostart.desktop'),
  )
endif

# Always started at login: the application itself reads the preference of the user,
# which an administrator can lock.
install_data(
  application_id + '.autostart.desktop',
  rename: application_id + '.desktop',
  install_dir: get_option('sysconfdir') / 'xdg' / 'autostart',
)

# Lets GNOME start the application for a search or for the global shortcut.
configure_file(
  input: application_id + '.service.in',
  output: application_id + '.service',
  configuration: {'BINDIR': get_option('prefix') / get_option('bindir')},
  install: true,
  install_dir: get_option('datadir') / 'dbus-1' / 'services',
)
install_data(
  application_id + '.search-provider.ini',
  install_dir: get_option('datadir') / 'gnome-shell' / 'search-providers',
)

install_data(
  'icons' / application_id + '.svg',
  install_dir: get_option('datadir') / 'icons' / 'hicolor' / 'scalable' / 'apps',
)
