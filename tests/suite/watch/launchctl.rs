use std::cell::RefCell;
use std::ffi::OsStr;
use std::path::Path;
use std::rc::Rc;

use rolane::watch::launchctl::{Answer, Launchctl};
use rolane::watch::login_service::Launchd;

type Asked = Rc<RefCell<Vec<String>>>;

const SERVICE: &str = "gui/501/dev.edudar.rolane.watch";

/// A `launchctl` that ends with `code`, and what it was asked.
fn launchctl(code: i32) -> (impl Launchd, Asked) {
    let asked = Asked::default();
    let heard = Rc::clone(&asked);
    let run = move |arguments: &[&OsStr]| {
        let words = arguments.iter().map(|word| word.to_string_lossy());
        heard.borrow_mut().push(words.collect::<Vec<_>>().join(" "));
        Ok(Answer {
            code: Some(code),
            errors: "because\n".into(),
        })
    };
    (Launchctl::new(501, run), asked)
}

#[test]
fn a_service_is_loaded_when_launchctl_can_print_it() {
    let (mut loaded, asked) = launchctl(0);
    assert_eq!(loaded.is_loaded(), Ok(true));
    assert_eq!(*asked.borrow(), [format!("print {SERVICE}")]);
    let (mut missing, _) = launchctl(113);
    assert_eq!(missing.is_loaded(), Ok(false));
    let error = launchctl(1).0.is_loaded().unwrap_err();
    assert!(error.contains("because"), "{error}");
}

#[test]
fn loading_bootstraps_the_agent_into_the_users_domain() {
    let (mut agents, asked) = launchctl(0);
    agents.load(Path::new("agent.plist")).unwrap();
    assert_eq!(*asked.borrow(), ["bootstrap gui/501 agent.plist"]);
    let error = launchctl(5).0.load(Path::new("agent.plist")).unwrap_err();
    assert!(error.contains("because"), "{error}");
}

#[test]
fn unloading_boots_the_service_out_even_if_it_takes_a_while() {
    let (mut agents, asked) = launchctl(0);
    agents.unload().unwrap();
    assert_eq!(*asked.borrow(), [format!("bootout {SERVICE}")]);
    // Still stopping, and already gone: the caller looks again either way.
    for code in [36, 113] {
        assert_eq!(launchctl(code).0.unload(), Ok(()), "{code}");
    }
    assert!(launchctl(1).0.unload().is_err());
}
