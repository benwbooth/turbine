//! A window in a dev container (a test of its own: the window's host is the
//! whole process's). Skipped where docker can't run, or hasn't the small
//! Debian image (the test doesn't pull it).

use std::path::PathBuf;
use std::time::{Duration, Instant};
use turbine::workbench::Workbench;
use turbine_ui::{App, Event, Surface};

const IMAGE: &str = "debian:stable-slim";

fn docker_ok() -> bool {
    std::process::Command::new("docker").args(["image", "inspect", IMAGE]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success())
}

fn screen(wb: &mut Workbench) -> String {
    let mut s = Surface::new(120, 36);
    wb.render(&mut s);
    s.to_text()
}

fn wait(wb: &mut Workbench, what: &str, secs: u64, mut f: impl FnMut(&mut Workbench) -> bool) {
    let start = Instant::now();
    while !f(wb) {
        wb.tick(Instant::now());
        std::thread::sleep(Duration::from_millis(10));
        assert!(start.elapsed() < Duration::from_secs(secs), "timed out waiting for {what}:\n{}", screen(wb));
    }
}

fn req(wb: &mut Workbench, cmd: serde_json::Value) {
    let (tx, rx) = std::sync::mpsc::channel();
    wb.request(cmd, tx);
    let start = Instant::now();
    loop {
        if rx.try_recv().is_ok() {
            return;
        }
        wb.tick(Instant::now());
        std::thread::sleep(Duration::from_millis(5));
        assert!(start.elapsed() < Duration::from_secs(30), "no answer");
    }
}

#[test]
fn a_window_in_a_dev_container() {
    if !docker_ok() {
        eprintln!("no docker, or no {IMAGE} image: skipped");
        return;
    }
    let dir = std::env::temp_dir().join(format!("turbine-devcontainer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(".devcontainer")).unwrap();
    let dir = std::fs::canonicalize(&dir).unwrap();
    std::fs::write(dir.join(".devcontainer/devcontainer.json"), format!("// test\n{{\"name\": \"Test\", \"image\": \"{IMAGE}\", \"containerEnv\": {{\"WHERE\": \"inside\"}}, \"postCreateCommand\": \"touch /tmp/created\"}}\n")).unwrap();
    std::fs::write(dir.join("notes.txt"), "a needle here\n").unwrap();
    let id = turbine_host::container::container_name(&dir);
    let _ = std::process::Command::new("docker").args(["rm", "-f", &id]).output();

    let mut wb = Workbench::new(&[PathBuf::from(format!("devcontainer://{}", dir.display()))]);
    wb.set_lsp_spawner(std::sync::Arc::new(|_, _| None));
    wb.driver_mut().cps = 0.0;
    wb.event(Event::Resize(120, 36));
    // Its files are here at once; then the container's up.
    wait(&mut wb, "the Explorer", 10, |wb| screen(wb).contains("notes.txt"));
    wait(&mut wb, "the container", 120, |wb| screen(wb).contains("Dev Container: Test"));
    // Programs run there: its Debian, its environment, its post-create.
    let o = turbine_host::current().shell("cat /etc/debian_version; echo $WHERE; ls /tmp/created; pwd").current_dir(&dir).output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains("inside") && out.contains("/tmp/created") && out.contains(&dir.display().to_string()), "{out}");
    // The container's own files (outside the project) are read there.
    assert!(turbine_host::fs::read_to_string(std::path::Path::new("/etc/debian_version")).is_ok());
    assert!(turbine_host::fs::is_file(std::path::Path::new("/etc/debian_version")));
    // A project file: opened, edited, saved, here.
    let f = dir.join("notes.txt");
    req(&mut wb, serde_json::json!({"cmd": "open", "path": f.display().to_string()}));
    wait(&mut wb, "the file", 30, |wb| screen(wb).contains("a needle here"));
    req(&mut wb, serde_json::json!({"cmd": "key", "key": "End"}));
    req(&mut wb, serde_json::json!({"cmd": "type", "text": " and more"}));
    req(&mut wb, serde_json::json!({"cmd": "key", "key": "Ctrl+S"}));
    wait(&mut wb, "the save", 30, |_| std::fs::read_to_string(&f).is_ok_and(|t| t == "a needle here and more\n"));
    // A terminal is a shell there.
    wb.run_command("terminal.new");
    std::thread::sleep(Duration::from_millis(500));
    req(&mut wb, serde_json::json!({"cmd": "type", "text": "echo where-$WHERE"}));
    req(&mut wb, serde_json::json!({"cmd": "key", "key": "Enter"}));
    wait(&mut wb, "the terminal", 30, |wb| screen(wb).contains("where-inside"));
    // A second window on it finds it running (no post-create again).
    let o = std::process::Command::new("docker").args(["exec", &id, "sh", "-c", "rm /tmp/created"]).output().unwrap();
    assert!(o.status.success());
    let cfg = turbine::workbench::read_devcontainer(&dir).unwrap();
    let again = turbine_host::Host::start_container(&dir, &cfg, false, &|_| {}).unwrap();
    assert!(!again.shell("test -e /tmp/created").output().unwrap().status.success());

    let _ = std::process::Command::new("docker").args(["rm", "-f", &id]).output();
    let _ = std::fs::remove_dir_all(&dir);
}
