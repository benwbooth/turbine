//! A window on another host, over `ssh localhost` (a test of its own: the
//! window's host is the whole process's). Skipped where ssh can't reach
//! localhost without asking for a password.

use std::path::PathBuf;
use std::time::{Duration, Instant};
use turbine::workbench::Workbench;
use turbine_ui::{App, Event, Surface};

fn ssh_ok() -> bool {
    std::process::Command::new("ssh").args(["-o", "BatchMode=yes", "-o", "ConnectTimeout=5", "localhost", "true"]).stdin(std::process::Stdio::null()).output().is_ok_and(|o| o.status.success())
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
fn a_window_on_another_host() {
    if !ssh_ok() {
        eprintln!("no ssh to localhost without a password: skipped");
        return;
    }
    let dir = std::env::temp_dir().join(format!("turbine-remote-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("calc")).unwrap();
    let dir = std::fs::canonicalize(&dir).unwrap();
    std::fs::write(dir.join("notes.txt"), "a needle here\n").unwrap();
    std::fs::write(dir.join("go.mod"), "module calc\n\ngo 1.21\n").unwrap();
    let go = std::process::Command::new("go").arg("version").output().is_ok_and(|o| o.status.success());
    if go {
        std::fs::write(dir.join("calc/calc_test.go"), "package calc\n\nimport \"testing\"\n\nfunc TestOk(t *testing.T) {}\n\nfunc TestBad(t *testing.T) {\n\tt.Errorf(\"nope\")\n}\n").unwrap();
    }
    let mut wb = Workbench::new(&[PathBuf::from(format!("ssh://localhost{}", dir.display()))]);
    wb.set_lsp_spawner(std::sync::Arc::new(|_, _| None));
    wb.driver_mut().cps = 0.0;
    wb.event(Event::Resize(120, 36));
    // Connected: the Explorer lists the folder there; the status bar says where.
    wait(&mut wb, "the connection", 60, |wb| {
        let t = screen(wb);
        t.contains("SSH: localhost") && t.contains("notes.txt")
    });
    assert_eq!(turbine_host::current().name(), Some("localhost"));
    // A file there: opened, edited, saved (over SFTP).
    let f = dir.join("notes.txt");
    req(&mut wb, serde_json::json!({"cmd": "open", "path": f.display().to_string()}));
    wait(&mut wb, "the file", 30, |wb| screen(wb).contains("a needle here"));
    req(&mut wb, serde_json::json!({"cmd": "key", "key": "End"}));
    req(&mut wb, serde_json::json!({"cmd": "type", "text": " and more"}));
    req(&mut wb, serde_json::json!({"cmd": "key", "key": "Ctrl+S"}));
    wait(&mut wb, "the save", 30, |_| std::fs::read_to_string(&f).is_ok_and(|t| t == "a needle here and more\n"));
    // Searched there (by ripgrep, when the host has it).
    wb.run_command("view.search");
    req(&mut wb, serde_json::json!({"cmd": "type", "text": "needle"}));
    req(&mut wb, serde_json::json!({"cmd": "key", "key": "Enter"}));
    wait(&mut wb, "the search", 30, |wb| screen(wb).contains("1 results in 1 files"));
    // Tests found and run there.
    if go {
        wb.run_command("view.testing");
        wait(&mut wb, "the tests found", 60, |wb| screen(wb).contains("TestBad"));
        wb.run_command("testing.run_all");
        wait(&mut wb, "the run", 120, |wb| screen(wb).contains("✓1 ✗1"));
        let t = screen(&mut wb);
        assert!(t.contains("✓ TestOk") && t.contains("✗ TestBad"), "{t}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
