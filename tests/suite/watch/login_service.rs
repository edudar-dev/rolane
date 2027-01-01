use std::env::{join_paths, temp_dir};
use std::path::{Path, PathBuf};

use rolane::watch::login_service::{search_path, stable_program};

#[test]
fn a_homebrew_cellar_path_becomes_the_link_an_upgrade_keeps() {
    for prefix in ["/opt/homebrew", "/usr/local"] {
        let cellar = PathBuf::from(format!("{prefix}/Cellar/rolane/0.3.0/bin/rolane"));
        let link = PathBuf::from(format!("{prefix}/opt/rolane/bin/rolane"));
        assert_eq!(stable_program(&cellar), link);
        assert_eq!(stable_program(&link), link);
    }
}

#[test]
fn other_paths_are_kept() {
    for path in [
        "/opt/homebrew/bin/rolane",
        "/home/octocat/.local/bin/rolane",
        "/work/rolane/target/debug/rolane",
        "/Cellar/rolane/bin/rolane",
    ] {
        assert_eq!(stable_program(Path::new(path)), Path::new(path));
    }
}

#[test]
fn only_absolute_folders_of_the_path_are_passed_on() {
    let (first, second) = (temp_dir().join("first"), temp_dir().join("second"));
    let mixed = join_paths([first.as_path(), Path::new("."), Path::new("bin"), &second]).unwrap();
    let kept = join_paths([&first, &second]).unwrap();
    assert_eq!(
        search_path(&mixed).unwrap().as_str(),
        kept.to_str().unwrap()
    );
    let none = join_paths([Path::new("bin")]).unwrap();
    assert!(search_path(&none).is_err());
}
