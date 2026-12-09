#[cfg(target_os = "macos")]
mod macos;

use crate::catalog::Application;
use crate::config::Config;

pub fn run(config: Config, applications: Vec<Application>) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        macos::run(config, applications)
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = (config, applications);
        Err("this launcher currently requires macOS".into())
    }
}
