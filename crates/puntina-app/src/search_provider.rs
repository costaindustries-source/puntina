// SPDX-License-Identifier: GPL-3.0-or-later
//! Shows the notes among the results of the search in the GNOME overview.
//!
//! See <https://developer.gnome.org/documentation/tutorials/search-provider.html>.

use gio::prelude::*;
use gtk::glib::clone;
use gtk::{gio, glib};
use puntina_core::NoteId;

use crate::application::Application;
use crate::placement::read;

const INTERFACE: &str = "org.gnome.Shell.SearchProvider2";
/// Also written in the `.search-provider.ini` file.
const PATH: &str = "/io/github/costaindustries_source/Puntina/SearchProvider";
const XML: &str = r#"
<node>
  <interface name="org.gnome.Shell.SearchProvider2">
    <method name="GetInitialResultSet">
      <arg name="terms" type="as" direction="in"/>
      <arg name="results" type="as" direction="out"/>
    </method>
    <method name="GetSubsearchResultSet">
      <arg name="previous_results" type="as" direction="in"/>
      <arg name="terms" type="as" direction="in"/>
      <arg name="results" type="as" direction="out"/>
    </method>
    <method name="GetResultMetas">
      <arg name="identifiers" type="as" direction="in"/>
      <arg name="metas" type="aa{sv}" direction="out"/>
    </method>
    <method name="ActivateResult">
      <arg name="identifier" type="s" direction="in"/>
      <arg name="terms" type="as" direction="in"/>
      <arg name="timestamp" type="u" direction="in"/>
    </method>
    <method name="LaunchSearch">
      <arg name="terms" type="as" direction="in"/>
      <arg name="timestamp" type="u" direction="in"/>
    </method>
  </interface>
</node>"#;

enum Call {
    Search(Vec<String>),
    Describe(Vec<String>),
    Open(String),
    ShowList(Vec<String>),
}

impl DBusMethodCall for Call {
    fn parse_call(
        _path: &str,
        _interface: Option<&str>,
        method: &str,
        parameters: glib::Variant,
    ) -> Result<Self, glib::Error> {
        match method {
            "GetInitialResultSet" => read(&parameters).map(|(terms,)| Self::Search(terms)),
            // Searching again is as fast as narrowing down the previous results.
            "GetSubsearchResultSet" => {
                read(&parameters).map(|(_, terms): (Vec<String>, Vec<String>)| Self::Search(terms))
            }
            "GetResultMetas" => read(&parameters).map(|(ids,)| Self::Describe(ids)),
            "ActivateResult" => {
                read(&parameters).map(|(id, _, _): (String, Vec<String>, u32)| Self::Open(id))
            }
            "LaunchSearch" => {
                read(&parameters).map(|(terms, _): (Vec<String>, u32)| Self::ShowList(terms))
            }
            _ => Err(glib::Error::new(gio::DBusError::UnknownMethod, method)),
        }
    }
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
            move |_, _, call| Ok(answer(&app, call))
        ))
        .build()
}

fn answer(app: &Application, call: Call) -> Option<glib::Variant> {
    match call {
        Call::Search(terms) => {
            let ids: Vec<String> =
                app.search(&terms.join(" ")).iter().map(|note| note.id.to_string()).collect();
            Some((ids,).to_variant())
        }
        Call::Describe(ids) => {
            let metas = ids.iter().filter_map(|id| describe(app, id));
            let metas = glib::Variant::array_from_iter::<glib::VariantDict>(metas);
            Some(glib::Variant::tuple_from_iter([metas]))
        }
        Call::Open(id) => {
            if let Some(id) = parse_id(&id) {
                app.open_note(id);
            }
            None
        }
        Call::ShowList(terms) => {
            app.show_search(&terms.join(" "));
            None
        }
    }
}

fn describe(app: &Application, id: &str) -> Option<glib::Variant> {
    // It may have been deleted since the search.
    let note = app.note(parse_id(id)?)?;
    let meta = glib::VariantDict::new(None);
    meta.insert("id", id);
    meta.insert("name", note.title().unwrap_or_default());
    meta.insert("description", note.summary());
    Some(meta.end())
}

fn parse_id(id: &str) -> Option<NoteId> {
    id.parse().ok().map(NoteId::new)
}
