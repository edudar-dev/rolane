mod agentapi;
mod handover;
mod install;
mod queue;
mod setup;
mod sidecar;

#[test]
fn the_sidecars_own_path_comes_before_the_installed_one() {
    use std::ffi::OsStr;
    use std::path::PathBuf;

    let own = std::env::join_paths(["/app/bin", "/usr/bin"]).unwrap();
    let installed = std::env::join_paths(["/tools/bin"]).unwrap();
    let installed = installed.to_str().unwrap();
    let path = rolane::antigravity::search_path(&own, installed).unwrap();
    let folders = std::env::split_paths(OsStr::new(&path)).collect::<Vec<PathBuf>>();
    assert_eq!(
        folders,
        ["/app/bin", "/usr/bin", "/tools/bin"].map(PathBuf::from)
    );
}
