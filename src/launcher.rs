use crate::catalog::{is_app_bundle, Application};
use std::io;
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn application(path: PathBuf) -> Application {
        Application {
            name: "Test".into(),
            path,
        }
    }

    #[test]
    fn rejects_paths_without_app_extension() {
        let error = launch_application(&application(std::env::temp_dir())).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    }

    #[test]
    fn rejects_missing_app_bundles() {
        let missing = std::env::temp_dir().join("capricorn-missing-bundle-for-tests.app");
        let error = launch_application(&application(missing)).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    }

    #[test]
    fn rejects_app_named_files() {
        let file = std::env::temp_dir().join(format!(
            "capricorn-launcher-file-{}.app",
            std::process::id()
        ));
        std::fs::write(&file, b"not a bundle").unwrap();
        let result = launch_application(&application(file.clone()));
        std::fs::remove_file(&file).unwrap();
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidInput);
    }
}
