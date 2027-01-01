use std::path::{Path, PathBuf};

use crate::support::temp_dir::TempDir;
use rolane::clones::{find_clone, github_folders, repositories};
use rolane::config::{DetectedRepo, Repo, origin::resolve_repo};

fn widget() -> Repo {
    Repo {
        owner: "my-org".to_owned(),
        name: "widget".to_owned(),
    }
}

/// A folder that looks like a clone; its `origin` is the text of the `origin` file.
fn add_clone(root: &TempDir, folder: &str, origin: &str) -> PathBuf {
    let path = root.0.join(folder);
    std::fs::create_dir_all(path.join(".git")).expect("creates clone");
    std::fs::write(path.join("origin"), origin).expect("writes origin");
    path
}

fn origin_file(folder: &Path) -> Result<DetectedRepo, String> {
    let url = std::fs::read_to_string(folder.join("origin")).map_err(|error| error.to_string())?;
    resolve_repo(None, || Ok(url))
}

fn find(roots: &[&TempDir]) -> Result<PathBuf, String> {
    let roots = roots.iter().map(|root| root.0.clone()).collect::<Vec<_>>();
    find_clone(&widget(), &roots, origin_file)
}

#[test]
fn finds_a_clone_by_origin_when_its_folder_has_another_name() {
    let root = TempDir::new();
    add_clone(&root, "widget", "https://github.com/my-org/other");
    let clone = add_clone(&root, "renamed", "git@github.com:My-Org/Widget.git");
    assert_eq!(find(&[&root]), Ok(clone));
}

#[test]
fn the_same_repository_name_on_another_provider_is_not_the_clone() {
    let root = TempDir::new();
    add_clone(&root, "widget", "https://gitlab.com/my-org/widget");
    let error = find(&[&root]).unwrap_err();
    assert!(error.contains("no clone of my-org/widget"), "{error}");
}

#[test]
fn a_linked_worktree_is_not_a_second_clone() {
    let root = TempDir::new();
    let clone = add_clone(&root, "widget", "https://github.com/my-org/widget");
    let worktree = root.0.join("worktree");
    std::fs::create_dir(&worktree).unwrap();
    std::fs::write(worktree.join(".git"), "gitdir: elsewhere").unwrap();
    std::fs::write(worktree.join("origin"), "https://github.com/my-org/widget").unwrap();
    assert_eq!(find(&[&root]), Ok(clone));
}

#[test]
fn a_root_listed_twice_does_not_make_two_clones() {
    let root = TempDir::new();
    let clone = add_clone(&root, "widget", "https://github.com/my-org/widget");
    assert_eq!(find(&[&root, &root]), Ok(clone));
}

#[test]
fn several_clones_are_an_error_that_lists_them() {
    let (first, second) = (TempDir::new(), TempDir::new());
    let one = add_clone(&first, "widget", "https://github.com/my-org/widget");
    let two = add_clone(&second, "copy", "https://github.com/my-org/widget");
    let error = find(&[&first, &second]).unwrap_err();
    for clone in [one, two] {
        assert!(error.contains(&clone.display().to_string()), "{error}");
    }
}

#[test]
fn a_missing_clone_error_says_which_folders_could_not_be_read() {
    let root = TempDir::new();
    let unread = root.0.join("local-only");
    std::fs::create_dir_all(unread.join(".git")).unwrap();
    let error = find(&[&root]).unwrap_err();
    assert!(error.contains("local-only"), "{error}");
}

#[test]
fn no_roots_and_a_missing_root_are_errors() {
    let error = find(&[]).unwrap_err();
    assert!(error.contains("code_roots"), "{error}");
    let missing = PathBuf::from("no-such-root-folder");
    let error = find_clone(&widget(), &[missing], origin_file).unwrap_err();
    assert!(error.contains("no-such-root-folder"), "{error}");
}

#[test]
fn every_github_repository_with_a_clone_is_listed_once() {
    let (first, second) = (TempDir::new(), TempDir::new());
    add_clone(&first, "one", "https://github.com/my-org/widget");
    add_clone(&first, "fork", "git@gitlab.com:my-org/elsewhere.git");
    add_clone(&first, "no-origin", "not a url");
    add_clone(&second, "again", "git@github.com:My-Org/Widget.git");
    add_clone(&second, "other", "https://github.com/my-org/gadget");
    let missing = first.0.join("missing");
    let roots = [missing, first.0.clone(), second.0.clone()];
    let (found, unreadable) = repositories(&roots, origin_file);
    let names = found.iter().map(|repo| repo.name.to_ascii_lowercase());
    assert_eq!(names.collect::<Vec<_>>(), ["gadget", "widget"]);
    assert_eq!(unreadable.len(), 1, "{unreadable:?}");
    assert!(unreadable[0].contains("missing"), "{unreadable:?}");
}

#[test]
fn finding_nothing_to_watch_says_which_folders_could_not_be_read() {
    let root = TempDir::new();
    let clone = add_clone(&root, "unread", "not a url");
    let (found, troubles) = repositories(std::slice::from_ref(&root.0), origin_file);
    assert!(found.is_empty());
    assert_eq!(troubles.len(), 1, "{troubles:?}");
    assert!(troubles[0].contains("nothing to watch"), "{troubles:?}");
    assert!(
        troubles[0].contains(&clone.display().to_string()),
        "{troubles:?}"
    );
}

#[test]
fn the_clones_to_read_are_those_on_github() {
    let root = TempDir::new();
    let clone = add_clone(&root, "widget", "https://github.com/my-org/widget");
    add_clone(&root, "elsewhere", "https://gitlab.com/my-org/widget");
    std::fs::create_dir_all(root.0.join("local-only/.git")).unwrap();
    let roots = [root.0.clone()];
    assert_eq!(github_folders(&roots, origin_file), Ok(vec![clone]));
    assert!(github_folders(&[root.0.join("missing")], origin_file).is_err());
}

#[test]
fn clones_that_cannot_be_read_are_named_when_there_is_none_to_read() {
    let root = TempDir::new();
    std::fs::create_dir_all(root.0.join("local-only/.git")).unwrap();
    let roots = [root.0.clone()];
    let error = github_folders(&roots, origin_file).unwrap_err();
    assert!(error.contains("local-only"), "{error}");
}
