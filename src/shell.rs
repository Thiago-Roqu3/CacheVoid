use crate::performance::system_file;
use std::{io, os::windows::process::CommandExt, process::Command};

pub fn run(script: &str) -> io::Result<String> {
    with_input(script, "")
}

// Keep data separate from PowerShell syntax, including names containing quotes.
pub fn command(script: &str, input: &str) -> io::Result<Command> {
    let exe =
        system_file(r"WindowsPowerShell\v1.0\powershell.exe").ok_or(io::ErrorKind::NotFound)?;
    let script = format!(
        "$ErrorActionPreference='Stop';[Console]::OutputEncoding=[Text.UTF8Encoding]::new();{script}"
    );
    let system = system_file("").ok_or(io::ErrorKind::NotFound)?;
    let mut cmd = Command::new(&exe);
    cmd.current_dir(system)
        .env("PSModulePath", exe.with_file_name("Modules"))
        .stdin(std::process::Stdio::null())
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .env("CACHEVOID_INPUT", input)
        .creation_flags(0x08000000);
    Ok(cmd)
}
pub fn with_input(script: &str, input: &str) -> io::Result<String> {
    let out = command(script, input)?.output()?;
    if !out.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&out.stderr).trim().to_owned(),
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[test]
fn shell_keeps_input_literal() {
    let text = "João ' \" $(1+2) | /";
    let output = with_input("[Console]::Write($env:CACHEVOID_INPUT)", text).unwrap();
    assert_eq!(output, text);
}
