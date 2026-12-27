project(
  'puntina',
  version: '0.1.2',
  license: 'GPL-3.0-or-later',
  meson_version: '>= 1.3',
)

application_id = 'io.github.costaindustries_source.Puntina'
gnome = import('gnome')
i18n = import('i18n')

# 4.20 for the dark colors in the style sheet.
dependency('gtk4', version: '>= 4.20')
dependency('libadwaita-1', version: '>= 1.8')
dependency('sqlite3')
find_program('blueprint-compiler')
find_program('cargo')

subdir('data')
subdir('extension')
subdir('po')

if get_option('profile') == 'development'
  cargo_profile = 'debug'
  locale_dir = meson.project_build_root() / 'po'
  # Shared with Cargo run by hand, so that nothing is compiled twice.
  cargo_target_dir = meson.project_source_root() / 'target'
else
  cargo_profile = 'release'
  locale_dir = get_option('prefix') / get_option('localedir')
  cargo_target_dir = meson.project_build_root() / 'cargo'
endif

# Cargo decides by itself what has to be compiled again.
puntina = custom_target(
  'puntina',
  output: 'puntina',
  build_by_default: true,
  build_always_stale: true,
  console: true,
  install: true,
  install_dir: get_option('bindir'),
  command: [
    'env',
    'PUNTINA_LOCALE_DIR=' + locale_dir,
    files('build-aux/cargo.sh'),
    meson.project_source_root(),
    cargo_target_dir,
    cargo_profile,
    '@OUTPUT@',
  ],
)

gnome.post_install(
  glib_compile_schemas: true,
  gtk_update_icon_cache: true,
  update_desktop_database: true,
)
