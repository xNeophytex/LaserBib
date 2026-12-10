use std::path::Path;
use std::process::Command;

#[cfg(target_os = "windows")]
fn hidden(command: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    command.creation_flags(0x0800_0000);
    command
}

pub fn open(path: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        hidden(Command::new("explorer").arg(path))
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Datei konnte nicht geöffnet werden: {e}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Datei konnte nicht geöffnet werden: {e}"))
    }
}

pub fn reveal(path: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let mut command = Command::new("cmd");
        command
            .arg("/C")
            .arg(format!("explorer /select,\"{}\"", path.replace('"', "")));
        hidden(&mut command)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Ordner konnte nicht geöffnet werden: {e}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let parent = Path::new(path)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string());
        open(&parent)
    }
}

pub fn rename(path: &str, new_name: &str) -> Result<String, String> {
    let trimmed = new_name.trim();
    if trimmed.is_empty() {
        return Err("Der Name ist leer".into());
    }
    if trimmed.chars().any(|c| "\\/:*?\"<>|".contains(c)) {
        return Err("Der Name enthält ein ungültiges Zeichen".into());
    }
    let source = Path::new(path);
    let parent = source
        .parent()
        .ok_or_else(|| "Der Ordner der Datei fehlt".to_string())?;
    let target = parent.join(trimmed);
    if target.exists() {
        return Err("Eine Datei mit diesem Namen gibt es schon".into());
    }
    std::fs::rename(source, &target).map_err(|e| format!("Umbenennen fehlgeschlagen: {e}"))?;
    Ok(target.to_string_lossy().to_string())
}

pub fn move_to(path: &str, target_dir: &str) -> Result<String, String> {
    let source = Path::new(path);
    let dir = Path::new(target_dir);
    if !dir.is_dir() {
        return Err("Der Zielordner existiert nicht".into());
    }
    let name = source
        .file_name()
        .ok_or_else(|| "Der Dateiname fehlt".to_string())?;
    let target = dir.join(name);
    if target.exists() {
        return Err("Im Zielordner gibt es schon eine Datei mit diesem Namen".into());
    }
    std::fs::rename(source, &target).map_err(|e| format!("Verschieben fehlgeschlagen: {e}"))?;
    Ok(target.to_string_lossy().to_string())
}

pub fn trash(path: &str) -> Result<(), String> {
    trash::delete(path).map_err(|e| format!("Datei konnte nicht in den Papierkorb: {e}"))
}
