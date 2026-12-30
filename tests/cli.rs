use std::process::Command;

#[test]
fn informational_flags_use_stdout() {
    for (flag, expected) in [
        ("--version", concat!("bindock ", env!("CARGO_PKG_VERSION"))),
        ("--help", "BINDOCK_SOCKET_GROUP"),
        ("-h", "Quickstart"),
        ("-V", env!("CARGO_PKG_VERSION")),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_bindock"))
            .arg(flag)
            .output()
            .unwrap();
        assert!(out.status.success());
        assert!(out.stderr.is_empty());
        assert!(String::from_utf8(out.stdout).unwrap().contains(expected));
    }
}

#[test]
fn unknown_flags_are_usage_errors() {
    for args in [
        vec!["--typo"],
        vec!["panel", "--typo"],
        vec!["demo-app", "--typo"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_bindock"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
        assert!(String::from_utf8(out.stderr).unwrap().contains("--typo"));
    }
}
