use std::process::Command;
#[test]
fn offline_demo() {
    let response = Command::new(env!("CARGO_BIN_EXE_droidless"))
        .arg("demo")
        .output()
        .unwrap();
    assert!(response.status.success());
    let json: serde_json::Value = serde_json::from_slice(&response.stdout).unwrap();
    assert_eq!(json["nodes"][0]["label"], "Agent & device");
}
#[test]
fn no_unchecked_shell_input() {
    for args in [
        vec!["-s", "test", "type", "test; echo"],
        vec!["-s", "test", "swipe", "1", "2", "3", "4;"],
        vec!["connect", "host:5555"],
    ] {
        let response = Command::new(env!("CARGO_BIN_EXE_droidless"))
            .args(args)
            .env("DROIDLESS_ADB", "no-such-adb")
            .output()
            .unwrap();
        assert!(!response.status.success());
        let json: serde_json::Value = serde_json::from_slice(&response.stderr).unwrap();
        assert!(json["error"].is_string());
    }
}
