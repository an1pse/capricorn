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
