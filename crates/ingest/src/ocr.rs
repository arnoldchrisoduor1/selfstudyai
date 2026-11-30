use std::path::Path;
use std::process::Command;

/// Run `OCR_COMMAND` with the file path as the last argument. No shell.
pub fn run_ocr(file_path: &Path) -> Result<String, String> {
    let raw = std::env::var("OCR_COMMAND").unwrap_or_default();
    let mut parts = split_command(&raw);
    if parts.is_empty() {
        return Err("ocr unavailable".into());
    }
    let program = parts.remove(0);
    if !command_exists(&program) {
        return Err("ocr unavailable".into());
    }
    let output = Command::new(&program)
        .args(&parts)
        .arg(file_path)
        .output()
        .map_err(|_| "ocr unavailable".to_string())?;
    if !output.status.success() {
        let line = String::from_utf8_lossy(&output.stderr);
        let line = line.lines().next().unwrap_or("ocr failed").trim();
        let shown = file_path.display().to_string();
        let line = line.replace(&shown, "").replace('\\', "/");
        let trimmed: String = line.trim().chars().take(200).collect();
        return Err(if trimmed.is_empty() {
            "ocr failed".into()
        } else {
            trimmed
        });
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        return Err("empty document".into());
    }
    Ok(text)
}

fn split_command(raw: &str) -> Vec<String> {
    raw.split_whitespace().map(ToOwned::to_owned).collect()
}

fn command_exists(program: &str) -> bool {
    if program.is_empty() {
        return false;
    }
    if Path::new(program).is_file() {
        return true;
    }
    let finder = if cfg!(windows) { "where" } else { "which" };
    Command::new(finder)
        .arg(program)
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}
