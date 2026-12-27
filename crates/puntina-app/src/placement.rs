// SPDX-License-Identifier: GPL-3.0-or-later
//! The D-Bus service used by the GNOME Shell extension, which places the notes on
//! the screen. The extension stores nothing: it asks here where a note goes and
//! reports here where the user moved it.

use gio::prelude::*;
use gtk::glib::clone;
use gtk::{gio, glib};
use puntina_core::Position;

use crate::application::Application;

const INTERFACE: &str = "io.github.costaindustries_source.Puntina.Placement1";
const PATH: &str = "/io/github/costaindustries_source/Puntina/Placement";
/// Windows are named by the D-Bus path that GTK gives them. An empty placement
/// means that the window is not a note.
const XML: &str = r#"
<node>
  <interface name="io.github.costaindustries_source.Puntina.Placement1">
    <method name="GetPlacement">
      <arg name="window" type="s" direction="in"/>
      <arg name="placement" type="a{sv}" direction="out"/>
    </method>
    <method name="SavePosition">
      <arg name="window" type="s" direction="in"/>
      <arg name="monitor" type="s" direction="in"/>
      <arg name="x" type="i" direction="in"/>
      <arg name="y" type="i" direction="in"/>
    </method>
    <signal name="PlacementChanged">
      <arg name="window" type="s"/>
    </signal>
  </interface>
</node>"#;
/// Far more than any monitor needs. Other programs can call this service too.
const MONITOR_MAX_BYTES: usize = 512;

enum Call {
    GetPlacement(String),
    SavePosition(String, Position),
}

impl DBusMethodCall for Call {
    fn parse_call(
        _path: &str,
        _interface: Option<&str>,
        method: &str,
        parameters: glib::Variant,
    ) -> Result<Self, glib::Error> {
        match method {
            "GetPlacement" => {
                let (window,) = read(&parameters)?;
                Ok(Self::GetPlacement(window))
            }
            "SavePosition" => {
                let (window, monitor, x, y): (String, String, i32, i32) = read(&parameters)?;
                if monitor.len() > MONITOR_MAX_BYTES {
                    return Err(invalid("the name of the monitor is too long"));
                }
                Ok(Self::SavePosition(window, Position { monitor, x, y }))
            }
            _ => Err(glib::Error::new(gio::DBusError::UnknownMethod, method)),
        }
    }
}

/// Reads the parameters of a call.
pub fn read<T: glib::variant::FromVariant>(parameters: &glib::Variant) -> Result<T, glib::Error> {
    parameters.get().ok_or_else(|| invalid("unexpected parameters"))
}

fn invalid(message: &str) -> glib::Error {
    glib::Error::new(gio::DBusError::InvalidArgs, message)
}

/// Makes the service available on the session bus.
pub fn register(
    app: &Application,
    connection: &gio::DBusConnection,
) -> Result<gio::RegistrationId, glib::Error> {
    let node = gio::DBusNodeInfo::for_xml(XML)?;
    let interface = node.lookup_interface(INTERFACE).expect("the interface is in the XML");
    connection
        .register_object(PATH, &interface)
        .typed_method_call::<Call>()
        .invoke_and_return(clone!(
            #[weak]
            app,
            #[upgrade_or_else]
            || Err(glib::Error::new(gio::DBusError::Failed, "Puntina is closing")),
            move |_, _, call| {
                match call {
                    Call::GetPlacement(window) => Ok(Some(placement(&app, &window))),
                    Call::SavePosition(window, position) => {
                        app.save_position(&window, &position).map(|()| None).map_err(|error| {
                            glib::Error::new(gio::DBusError::Failed, &error.to_string())
                        })
                    }
                }
            }
        ))
        .build()
}

/// Tells the extension to ask again about a window.
pub fn emit_changed(
    connection: &gio::DBusConnection,
    window_path: &str,
) -> Result<(), glib::Error> {
    let parameters = (window_path,).to_variant();
    connection.emit_signal(None, PATH, INTERFACE, "PlacementChanged", Some(&parameters))
}

fn placement(app: &Application, window_path: &str) -> glib::Variant {
    let reply = glib::VariantDict::new(None);
    if let Some(note) = app.note_at(window_path) {
        reply.insert("pinned", note.pinned);
        if let Some(position) = note.position {
            reply.insert("monitor", position.monitor);
            reply.insert("x", position.x);
            reply.insert("y", position.y);
        }
    }
    glib::Variant::tuple_from_iter([reply.end()])
}
