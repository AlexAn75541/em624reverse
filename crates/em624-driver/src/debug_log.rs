use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_LOG_BYTES: u64 = 4 * 1024 * 1024; // 4 MiB rotation threshold

#[derive(Debug, Default)]
struct LoggerState {
    log_path: Option<PathBuf>,
    verbose: bool,
    mirror_stderr: bool,
    initialized: bool,
}

static LOGGER: OnceLock<Mutex<LoggerState>> = OnceLock::new();

fn state() -> &'static Mutex<LoggerState> {
    LOGGER.get_or_init(|| {
        let env_verbose = std::env::var("EM624_DEBUG").ok().is_some_and(|v| {
            matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes")
        });
        Mutex::new(LoggerState {
            log_path: None,
            verbose: env_verbose,
            mirror_stderr: env_verbose,
            initialized: false,
        })
    })
}

fn format_timestamp() -> String {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let total_secs = dur.as_secs();
    let millis = dur.subsec_millis();
    let secs = total_secs % 60;
    let mins = (total_secs / 60) % 60;
    let hours = (total_secs / 3600) % 24;
    format!("{hours:02}:{mins:02}:{secs:02}.{millis:03}")
}

fn current_tid() -> String {
    let id = format!("{:?}", std::thread::current().id());
    id.trim_start_matches("ThreadId(")
        .trim_end_matches(')')
        .to_string()
}

pub fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 3);
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02X}");
    }
    out
}

pub fn init(log_path: Option<PathBuf>, verbose: bool, mirror_stderr: bool) {
    let env_verbose = std::env::var("EM624_DEBUG")
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"));
    let final_verbose = verbose || env_verbose;
    let final_mirror = mirror_stderr || env_verbose;

    {
        let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ref p) = log_path {
            if let Some(parent) = p.parent() {
                let _ = fs::create_dir_all(parent);
            }
        }
        guard.log_path = log_path;
        guard.verbose = final_verbose;
        guard.mirror_stderr = final_mirror;
        guard.initialized = true;
    }

    let exe = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "<unknown>".to_string());
    log(
        "SESSION_START",
        &format!(
            "pid={} os={} arch={} verbose={} mirror_stderr={} exe={}",
            std::process::id(),
            std::env::consts::OS,
            std::env::consts::ARCH,
            final_verbose,
            final_mirror,
            exe
        ),
    );
}

pub fn set_log_path(log_path: PathBuf) {
    if let Some(parent) = log_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let old = {
        let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
        let old = guard.log_path.clone();
        guard.log_path = Some(log_path.clone());
        old
    };
    log(
        "LOGGER",
        &format!("relocated log path: {:?} -> {}", old, log_path.display()),
    );
}

pub fn set_verbose(enabled: bool) {
    let env_verbose = std::env::var("EM624_DEBUG")
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"));
    let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
    guard.verbose = enabled || env_verbose;
    drop(guard);
    log("LOGGER", &format!("verbose={}", enabled || env_verbose));
}

pub fn set_mirror_stderr(enabled: bool) {
    let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
    guard.mirror_stderr = enabled;
}

pub fn is_verbose() -> bool {
    state().lock().unwrap_or_else(|e| e.into_inner()).verbose
}

pub fn log(tag: &str, msg: &str) {
    write_entry(tag, msg, false);
}

pub fn trace(tag: &str, msg: &str) {
    write_entry(tag, msg, true);
}

fn sanitize_log_field(input: &str) -> String {
    input
        .chars()
        .map(|c| if c.is_ascii_control() { ' ' } else { c })
        .collect()
}

fn write_entry(tag: &str, msg: &str, trace_only: bool) {
    let guard = state().lock().unwrap_or_else(|e| e.into_inner());
    if trace_only && !guard.verbose {
        return;
    }
    let clean_tag = sanitize_log_field(tag);
    let clean_msg = sanitize_log_field(msg);
    let line = format!(
        "[{}] [TID:{}] [{}] {}",
        format_timestamp(),
        current_tid(),
        clean_tag,
        clean_msg
    );
    if guard.mirror_stderr {
        eprintln!("{line}");
    }
    if let Some(ref path) = guard.log_path {
        if let Ok(meta) = fs::metadata(path) {
            if meta.len() >= MAX_LOG_BYTES {
                let prev = path.with_extension("prev.log");
                let _ = fs::remove_file(&prev);
                let _ = fs::rename(path, prev);
            }
        }
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let mut opts = OpenOptions::new();
        opts.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        if let Ok(mut file) = opts.open(path) {
            let _ = writeln!(file, "{line}");
            let _ = file.flush();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_hex_cleanly() {
        assert_eq!(hex(&[0x40, 0x05, 0x00, 0xa4, 0x0f]), "40 05 00 A4 0F");
        assert_eq!(hex(&[]), "");
    }

    #[test]
    fn writes_verbose_entries_to_file() {
        let log_file = std::env::temp_dir().join(format!(
            "em624_debug_test_{}_{}.log",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        init(Some(log_file.clone()), true, false);
        assert!(is_verbose());
        log("TEST_LOG", "normal log entry");
        trace("TEST_TRACE", "verbose trace entry");

        let content = fs::read_to_string(&log_file).unwrap();
        assert!(content.contains("[SESSION_START]"));
        assert!(content.contains("[TEST_LOG] normal log entry"));
        assert!(content.contains("[TEST_TRACE] verbose trace entry"));

        let _ = fs::remove_file(&log_file);
    }

    #[test]
    fn sanitizes_control_chars_in_log_entries() {
        let cleaned = sanitize_log_field("ok\r\n[FAKE] injected\x1b[31m");
        assert!(!cleaned.contains('\r'));
        assert!(!cleaned.contains('\n'));
        assert!(!cleaned.contains('\x1b'));
    }
}
