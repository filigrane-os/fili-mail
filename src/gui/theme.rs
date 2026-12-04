// Theme of the window. The theme is read by the kit (fili_ui::theme): ~/.config/filigrane/fili-mail.toml over the
// shared theme.toml over the theme in use ([theme] base) over the reference.
use fili_ui::theme as kit;

const APP: &str = "fili-mail";

// Theme merged by the kit's reader: the application's file over theme.toml over the theme in use ([theme] base)
// over the reference, as JSON
pub fn theme_json() -> String {
    kit::theme_json(Some(APP))
}
