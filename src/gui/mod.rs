//! Facteur's window: Qt Quick interface (qml/) over the mail engine of this crate.
use fili_ui as _;

pub mod appearance;
// The cxx-qt bridge: its generated glue is unsafe (cxx-qt takes no attribute inside the bridge module)
#[allow(unsafe_code, clippy::unnecessary_box_returns)]
pub mod bridge;
pub mod i18n;
pub mod theme;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

// The one C++ function of the crate outside the cxx-qt bridge
#[allow(unsafe_code)]
mod html {
    unsafe extern "C" {
        // src/gui/html/htmlview.cpp: the HTML reader as `Fili.Html 1.0`
        fn fili_register_html_view();
    }

    /// Registers the QML type of the HTML reader: once the application object exists, before an engine loads.
    pub fn register() {
        // SAFETY: a C function without arguments; the caller runs it at the point Qt requires (see above)
        unsafe { fili_register_html_view() };
    }
}

/// Open the window; returns the process exit code.
pub fn run() -> i32 {
    // Static initializers of the Qt side (cxx-qt types, this crate, the QML module). Named here, they are linked in:
    // the package also has a library crate, which hides them from the linker otherwise.
    cxx_qt::init_crate!(cxx_qt_lib);
    cxx_qt::init_crate!(fili_mail);
    cxx_qt::init_qml_module!("Fili.Mail");
    // A sent message waits 10 s in the outbox: the footer offers Undo and Send Now meanwhile
    fili_mail::outbox::set_send_delay(10);
    // Without a platform theme, Qt draws its own file dialog; through the portal, "Attach files" opens the desktop's
    // file chooser (Casier on Filigrane). Must be set before the application object exists.
    if std::env::var_os("QT_QPA_PLATFORMTHEME").is_none() {
        // Nothing else runs yet (single thread, before Qt starts)
        fili_mail::sys::set_env("QT_QPA_PLATFORMTHEME", Some("xdgdesktopportal".as_ref()));
    }
    // The log of the window process (the daemon has its own): before Qt starts, so that its messages are caught from the start
    fili_mail::logs::init(
        "fili-mail",
        "filigrane-os/fili-mail",
        option_env!("FILI_MAIL_GIT").unwrap_or(env!("CARGO_PKG_VERSION")),
        fili_mail::window_parts::incidents_on(),
    );
    fili_mail::logs::capture_qt();
    let mut app = QGuiApplication::new();
    // Wayland app-id (niri rules, fili-mail.desktop)
    QGuiApplication::set_desktop_file_name(&QString::from("fili-mail"));
    // The application object exists and no engine has loaded yet
    html::register();
    fili_ui::init_editor();
    let mut engine = QQmlApplicationEngine::new();
    if let Some(mut engine) = engine.as_mut() {
        // Development (`make run`): the QML is read from the source folders instead of the binary, so a change of a .qml file
        // needs no build. FILI_QML_DIR holds Main.qml, FILI_UI_QML the kit.
        if let Ok(dir) = std::env::var("FILI_UI_QML") {
            engine.as_mut().add_import_path(&QString::from(&dir));
        }
        match std::env::var("FILI_QML_DIR") {
            Ok(dir) => engine.load(&QUrl::from(&format!("file://{dir}/Main.qml"))),
            Err(_) => engine.load(&QUrl::from("qrc:/qt/qml/Fili/Mail/qml/Main.qml")),
        }
    }
    match app.as_mut() {
        Some(app) => app.exec(),
        None => 1,
    }
}
