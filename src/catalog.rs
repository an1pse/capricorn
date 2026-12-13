use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use walkdir::{DirEntry, WalkDir};

#[derive(Clone, Debug)]
pub struct Application {
    pub name: String,
    pub path: PathBuf,
}

pub fn discover(search_dirs: &[PathBuf]) -> Vec<Application> {
    let mut applications = Vec::new();
    let mut seen_paths = HashSet::new();

    for root in search_dirs {
        if is_app_bundle(root) {
            add_application(root, &mut seen_paths, &mut applications);
            continue;
        }

        if !root.is_dir() {
            continue;
        }

        let walker = WalkDir::new(root)
            .follow_links(false)
            .max_depth(8)
            .into_iter()
            .filter_entry(|entry| !inside_app_bundle(entry));

        for entry in walker.filter_map(Result::ok) {
            if entry.file_type().is_dir() && is_app_bundle(entry.path()) {
                add_application(entry.path(), &mut seen_paths, &mut applications);
            }
        }
    }

    applications.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.path.cmp(&right.path))
    });
    applications
}

fn inside_app_bundle(entry: &DirEntry) -> bool {
    if entry.depth() == 0 {
        return false;
    }

    entry.path().ancestors().skip(1).any(is_app_bundle)
}

pub(crate) fn is_app_bundle(path: &Path) -> bool {
    path.extension()
        .and_then(OsStr::to_str)
        .is_some_and(|extension| extension.eq_ignore_ascii_case("app"))
}

fn add_application(
    path: &Path,
    seen_paths: &mut HashSet<PathBuf>,
    applications: &mut Vec<Application>,
) {
    if !path.is_dir() {
        return;
    }

    let canonical_path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    if !seen_paths.insert(canonical_path.clone()) {
        return;
    }

    let name = path
        .file_stem()
        .and_then(OsStr::to_str)
        .unwrap_or("Application")
        .to_owned();

    applications.push(Application {
        name,
        path: canonical_path,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            static COUNTER: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "capricorn-catalog-{}-{}",
                std::process::id(),
                COUNTER.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path.canonicalize().unwrap())
        }

        fn dir(&self, relative: &str) -> PathBuf {
            let path = self.0.join(relative);
            fs::create_dir_all(&path).unwrap();
            path
        }

        fn file(&self, relative: &str) -> PathBuf {
            let path = self.0.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, b"").unwrap();
            path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn names(applications: &[Application]) -> Vec<&str> {
        applications.iter().map(|app| app.name.as_str()).collect()
    }

    #[test]
    fn recognizes_app_extension_case_insensitively() {
        assert!(is_app_bundle(Path::new("/Applications/Safari.app")));
        assert!(is_app_bundle(Path::new("/Applications/Legacy.APP")));
        assert!(!is_app_bundle(Path::new("/Applications/Utilities")));
        assert!(!is_app_bundle(Path::new("/Applications/notes.application")));
    }

    #[test]
    fn discovers_bundles_in_nested_folders() {
        let root = TempDir::new();
        root.dir("Safari.app");
        root.dir("Utilities/Terminal.app");
        root.dir("Games/Puzzles/Chess.app");

        let applications = discover(&[root.0.clone()]);
        assert_eq!(names(&applications), ["Chess", "Safari", "Terminal"]);
    }

    #[test]
    fn skips_bundles_nested_inside_other_bundles() {
        let root = TempDir::new();
        root.dir("Xcode.app/Contents/Developer/Applications/Simulator.app");

        let applications = discover(&[root.0.clone()]);
        assert_eq!(names(&applications), ["Xcode"]);
    }

    #[test]
    fn ignores_plain_folders_and_app_named_files() {
        let root = TempDir::new();
        root.dir("Utilities");
        root.file("Fake.app");
        root.file("readme.txt");

        assert!(discover(&[root.0.clone()]).is_empty());
    }

    #[test]
    fn ignores_missing_search_dirs() {
        let root = TempDir::new();
        assert!(discover(&[root.0.join("does-not-exist")]).is_empty());
    }

    #[test]
    fn accepts_a_bundle_given_directly_as_search_dir() {
        let root = TempDir::new();
        let bundle = root.dir("Direct.app");

        let applications = discover(&[bundle.clone()]);
        assert_eq!(names(&applications), ["Direct"]);
        assert_eq!(applications[0].path, bundle);
    }

    #[test]
    fn lists_each_bundle_once_across_overlapping_search_dirs() {
        let root = TempDir::new();
        let utilities = root.dir("Utilities");
        root.dir("Utilities/Terminal.app");

        let applications = discover(&[root.0.clone(), utilities, root.0.clone()]);
        assert_eq!(names(&applications), ["Terminal"]);
    }

    #[test]
    fn sorts_names_case_insensitively() {
        let root = TempDir::new();
        root.dir("zed.app");
        root.dir("Alacritty.app");
        root.dir("iTerm.app");

        let applications = discover(&[root.0.clone()]);
        assert_eq!(names(&applications), ["Alacritty", "iTerm", "zed"]);
    }

    #[test]
    fn stores_canonical_bundle_paths() {
        let root = TempDir::new();
        let bundle = root.dir("Utilities/Console.app");
        let indirect = root.0.join("Utilities/../Utilities");

        let applications = discover(&[indirect]);
        assert_eq!(applications[0].path, bundle);
    }
}
