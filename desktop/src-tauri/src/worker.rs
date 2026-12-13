//! Runs the `lt-parse` worker as a separate process with a time limit, so a bad
//! file can crash or hang only the worker. The worker never opens the vault.

use serde_json::Value;
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(45);
const MAX_OUT: u64 = 64 * 1024 * 1024;

fn worker_path() -> Result<std::path::PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("no app folder")?;
    let name = if cfg!(windows) { "lt-parse.exe" } else { "lt-parse" };
    let p = dir.join(name);
    // An empty file is the stand-in build.rs makes when the sidecar wasn't built (tests, a dev build).
    if std::fs::metadata(&p).map(|m| m.len() > 0).unwrap_or(false) { Ok(p) } else { Err("the file reader (lt-parse) is missing; reinstall LifeThrift".into()) }
}

pub fn run(op: &str, file: &std::path::Path, args: &Value) -> Result<Value, String> {
    let mut cmd = Command::new(worker_path()?);
    cmd.arg(op).arg(file).arg(args.to_string()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = cmd.spawn().map_err(|e| format!("couldn't start the file reader: {e}"))?;
    // Drain stdout on its own thread while the worker runs. Reading only after
    // it exits deadlocks once the output is bigger than the pipe buffer
    // (about 4 KB on Windows, i.e. any real statement).
    let pipe = child.stdout.take().ok_or("no output")?;
    let reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        let n = pipe.take(MAX_OUT + 1).read_to_end(&mut out);
        (n, out)
    });
    let start = Instant::now();
    loop {
        // Reader stopped but the worker is still alive: it hit the output cap.
        if reader.is_finished() && child.try_wait().map_err(|e| e.to_string())?.is_none() {
            std::thread::sleep(Duration::from_millis(200));
            if child.try_wait().map_err(|e| e.to_string())?.is_none() {
                let _ = child.kill();
                let _ = child.wait();
                return Err("the file reader returned too much data and was stopped".into());
            }
        }
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(_) => break,
            None if start.elapsed() > LIMIT => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("reading the file took too long and was stopped".into());
            }
            None => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    let (n, bytes) = reader.join().map_err(|_| "the file reader crashed".to_string())?;
    n.map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_OUT {
        return Err("the file reader returned too much data".into());
    }
    let out = String::from_utf8(bytes).map_err(|_| "the file reader returned nothing usable".to_string())?;
    let v: Value = serde_json::from_str(out.trim()).map_err(|_| "the file reader returned nothing usable".to_string())?;
    if v["ok"] == true {
        Ok(v["result"].clone())
    } else {
        Err(v["error"].as_str().unwrap_or("couldn't read the file").to_string())
    }
}
