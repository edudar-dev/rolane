use std::env::{join_paths, temp_dir};
use std::path::{Path, PathBuf};

use crate::support::temp_dir::TempDir;
use rolane::watch::login_service::{LABEL, plist, plist_path, search_path, stable_program};

#[test]
fn the_agent_file_is_named_after_its_label_among_the_users_agents() {
    assert_eq!(LABEL, "dev.edudar.rolane.watch");
    let expected = Path::new("home/Library/LaunchAgents/dev.edudar.rolane.watch.plist");
    assert_eq!(plist_path(Path::new("home")), expected);
}

#[test]
fn the_agent_runs_the_service_at_login_and_leaves_sessions_running() {
    let text = plist("/bin/rolane", "/usr/bin:/bin", "/Users/octocat");
    for part in [
        "<key>Label</key>\n\t<string>dev.edudar.rolane.watch</string>",
        "<string>/bin/rolane</string>\n\t\t<string>watch</string>\n\t\t<string>--as-service</string>",
        "<key>PATH</key>\n\t\t<string>/usr/bin:/bin</string>",
        "<key>WorkingDirectory</key>\n\t<string>/Users/octocat</string>",
        "<key>RunAtLoad</key>\n\t<true/>",
        "<key>KeepAlive</key>\n\t<true/>",
        "<key>ThrottleInterval</key>\n\t<integer>300</integer>",
        "<key>AbandonProcessGroup</key>\n\t<true/>",
    ] {
        assert!(text.contains(part), "missing {part} in\n{text}");
    }
    // Output goes to the watcher's own log, which has a bounded size.
    assert!(!text.contains("StandardOutPath"), "{text}");
}

#[test]
fn paths_with_markup_characters_stay_text() {
    let text = plist("/a&b/<rolane>", "/bin", "/home");
    assert!(
        text.contains("<string>/a&amp;b/&lt;rolane&gt;</string>"),
        "{text}"
    );
}

/// macOS checks the file with its own reader, as launchd would.
#[cfg(target_os = "macos")]
#[test]
fn macos_reads_the_agent_file() {
    let folder = TempDir::new();
    let path = folder.0.join("agent.plist");
    std::fs::write(&path, plist("/a&b/rolane", "/bin", "/home")).unwrap();
    let lint = std::process::Command::new("plutil")
        .arg("-lint")
        .arg(&path)
        .output()
        .unwrap();
    assert!(lint.status.success(), "{lint:?}");
}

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
