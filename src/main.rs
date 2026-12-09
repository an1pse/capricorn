mod catalog;
mod config;
mod launcher;
mod search;
mod ui;

use config::Config;

fn main() {
    let config = Config::load();
    let applications = catalog::discover(&config.application_search_dirs());

    eprintln!("Indexed {} application bundles.", applications.len());

    if let Err(error) = ui::run(config, applications) {
        eprintln!("Could not start the launcher: {error}");
        std::process::exit(1);
    }
}
