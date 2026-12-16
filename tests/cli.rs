use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};
static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "whynome-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(path.join("shortcuts")).unwrap();
        Self(path)
    }
    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_whynome"))
            .arg("--config-dir")
            .arg(&self.0)
            .args(args)
            .output()
            .unwrap()
    }
    fn write(&self, file: &str, text: &str) {
        fs::write(self.0.join(file), text).unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn entry(id: &str, action: &str, enabled: bool) -> String {
    format!(
        "schema_version=1\n[[shortcuts]]\nid='{id}'\nscope='app:kitty'\nkeys=['Shift+Ctrl+C']\naction='{action}'\nsource='test'\nenabled={enabled}\n"
    )
}
#[test]
fn user_overrides_and_disables_builtins() {
    let f = Fixture::new();
    f.write("shortcuts/kitty.toml", &entry("kitty.copy", "CUSTOM", true));
    let out = f.run(&["list", "--app", "kitty", "--prefix", "Ctrl+Shift"]);
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("CUSTOM"));
    assert!(!text.contains("复制选区"));
    f.write(
        "shortcuts/kitty.toml",
        &entry("kitty.copy", "CUSTOM", false),
    );
    let out = f.run(&["list", "--app", "kitty"]);
    assert!(out.status.success());
    assert!(!String::from_utf8(out.stdout).unwrap().contains("CUSTOM"));
}
#[test]
fn reject_duplicate_ids_and_invalid_schema() {
    let f = Fixture::new();
    f.write("shortcuts/a.toml", &entry("kitty.copy", "A", true));
    f.write("shortcuts/b.toml", &entry("kitty.copy", "B", true));
    let out = f.run(&["validate"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("duplicate user id"));
    fs::remove_file(f.0.join("shortcuts/b.toml")).unwrap();
    for body in [
        entry("kitty.copy", "A", true).replace("schema_version=1", "schema_version=2"),
        entry("kitty.copy", "A", true).replace("keys=['Shift+Ctrl+C']", "keys=[]"),
        entry("kitty.copy", "A", true) + "typo=true\n",
    ] {
        f.write("shortcuts/a.toml", &body);
        assert!(!f.run(&["validate"]).status.success(), "{body}");
    }
}
#[test]
fn init_is_non_destructive_and_context_is_exact() {
    let f = Fixture::new();
    assert!(f.run(&["init"]).status.success());
    let path = f.0.join("config.toml");
    let text = fs::read_to_string(&path).unwrap().replace("1500", "1900");
    fs::write(&path, &text).unwrap();
    assert!(f.run(&["init"]).status.success());
    assert_eq!(fs::read_to_string(path).unwrap(), text);
    assert!(f.run(&["validate"]).status.success());
    assert!(f.run(&["list", "--app", "Kitty"]).stdout.is_empty());
    assert!(
        !f.run(&["list", "--app", "kitty", "--prefix", "Control"])
            .status
            .success()
    );
}
#[test]
fn sequence_tools_and_desktop_fallback() {
    let f = Fixture::new();
    f.write("shortcuts/extra.toml", "schema_version=1\n[[shortcuts]]\nid='desktop.help'\nscope='desktop'\nkeys=['Super+F1']\naction='桌面帮助'\nsource='test'\n[[shortcuts]]\nid='tmux.new'\nscope='tool:tmux'\nkeys=['Ctrl+B','C']\naction='新建窗口'\nsource='test'");
    let out = f.run(&["list", "--app", "unknown"]);
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("桌面帮助"));
    assert!(!text.contains("新建窗口"));
    let out = f.run(&[
        "list", "--app", "kitty", "--tool", "tmux", "--prefix", "Ctrl",
    ]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("Ctrl+B → C"));
}

#[test]
fn config_version_and_bounds_are_enforced() {
    let f = Fixture::new();
    for config in [
        "hold_ms=3000",
        "schema_version=2",
        "schema_version=1\nhold_ms=0",
        "schema_version=1\ntrigger='Ctrl+'",
        "schema_version=1\nunknown=true",
    ] {
        f.write("config.toml", config);
        assert!(!f.run(&["validate"]).status.success(), "{config}");
    }
    f.write("config.toml", "schema_version=1");
    assert!(f.run(&["validate"]).status.success());
}

#[test]
fn query_combines_action_app_and_exact_chord() {
    let f = Fixture::new();
    for query in ["kitty 新建标签页", "t + shift + control"] {
        let out = f.run(&["list", "--app", "kitty", "--query", query]);
        assert!(out.status.success());
        let text = String::from_utf8(out.stdout).unwrap();
        assert_eq!(text.lines().count(), 1);
        assert!(text.contains("Ctrl+Shift+T") && text.contains("新建标签页"));
    }
    let out = f.run(&["list", "--app", "kitty", "--query", "Ctrl+T"]);
    assert!(out.status.success());
    assert!(out.stdout.is_empty());
}
