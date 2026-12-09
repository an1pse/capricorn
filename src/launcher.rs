use crate::catalog::Application;
use std::io;
use std::path::Path;
use std::process::Command;

pub fn launch_application(application: &Application) -> io::Result<()> {
    if !is_app_bundle(&application.path) || !application.path.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "selection is not an application bundle",
        ));
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("/usr/bin/open")
            .arg("-a")
            .arg(&application.path)
            .spawn()
            .map(|_| ())
    }

    #[cfg(not(target_os = "macos"))]
    {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "application launching is only supported on macOS",
        ))
    }
}

fn is_app_bundle(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("app"))
}
