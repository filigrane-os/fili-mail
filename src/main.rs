mod ctl;
#[cfg(feature = "gui")]
mod gui;

fn main() {
    // No argument: the window (Facteur). Everything else is the command line and the daemon, which never start Qt.
    #[cfg(feature = "gui")]
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let cwd = std::env::current_dir().unwrap_or_default();
        // A message: link (in a note, in any application): that message, in the open window when there is one
        let others: Vec<&String> = args
            .iter()
            .filter(|a| !fili_mail::window_parts::is_flag(a))
            .collect();
        if let [link] = others[..]
            && fili_mail::message_link::is_link(link)
        {
            if fili_mail::message_link::parse(link).is_none() {
                eprintln!("fili-mail: not a message link");
                std::process::exit(1);
            }
            if ctl::send_compose(link) {
                ctl::focus_existing();
                return;
            }
            // Nothing else runs yet (single thread, before Qt starts); the window reads it once at start
            fili_mail::sys::set_env("FILI_MAILTO", Some(link.as_ref()));
            if ctl::focus_existing() {
                return;
            }
            std::process::exit(gui::run());
        }
        if let Some(mut compose) = fili_mail::window_parts::window_args(&args, &cwd) {
            // A mailto: link (the desktop's mail handler) or files to attach (--attach): a new message, in the open window
            // when there is one
            compose.files.retain(|f| {
                let ok = fili_mail::window_parts::attachable(f);
                if !ok {
                    eprintln!("fili-mail: not a file, not attached: {}", f.display());
                }
                ok
            });
            if !compose.is_empty() {
                let command = if compose.files.is_empty() {
                    compose.mailto.clone().unwrap_or_default()
                } else {
                    compose.to_command()
                };
                if ctl::send_compose(&command) {
                    ctl::focus_existing();
                    return;
                }
                // Nothing else runs yet (single thread, before Qt starts); the window reads it once at start
                fili_mail::sys::set_env("FILI_MAILTO", Some(command.as_ref()));
            }
            if ctl::focus_existing() {
                return;
            }
            std::process::exit(gui::run());
        }
    }
    // fili-mail ctl ...: command an open window (menu of the fili-bar); never starts Qt
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "ctl") {
        match ctl::run(&args[2..]) {
            Ok(answer) => println!("{answer}"),
            Err(e) => {
                eprintln!("fili-mail ctl: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    #[cfg(windows)]
    {
        // Windows reserves only 1 MiB for the executable's initial thread.
        // The shared CLI/backend dispatch futures need the same stack budget
        // as the Unix entry point, including in unoptimized native test builds.
        let result = std::thread::Builder::new()
            .name("fili-mail-main".into())
            .stack_size(8 * 1024 * 1024)
            .spawn(fili_mail::cli::run)
            .expect("start backend entry thread")
            .join();
        if let Err(panic) = result {
            std::panic::resume_unwind(panic);
        }
    }
    #[cfg(not(windows))]
    fili_mail::cli::run();
}
