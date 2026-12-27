extension_uuid = 'puntina@costaindustries-source.github.io'
extension_dir = get_option('datadir') / 'gnome-shell' / 'extensions' / extension_uuid

configure_file(
  input: 'metadata.json.in',
  output: 'metadata.json',
  configuration: {'UUID': extension_uuid, 'VERSION': meson.project_version()},
  install: true,
  install_dir: extension_dir,
)
install_data('extension.js', 'monitors.js', 'placer.js', install_dir: extension_dir)
