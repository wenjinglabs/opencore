// SPDX-License-Identifier: Apache-2.0
mod runner;

use openbridge_isa::{translate_array_into, translate_into, Isa, MAX_INPUT, MAX_OUTPUT};
use std::io::{self, BufRead, Read, Write};

const TRANSLATE_USAGE: &str = "usage: openbridge-isa x64|arm64|x64-array|arm64-array";

fn run() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let (source, array) = match (args.next().as_deref().and_then(|s| s.to_str()), args.next()) {
        (Some("x64"), None) => (Isa::X64, false),
        (Some("arm64"), None) => (Isa::Arm64, false),
        (Some("x64-array"), None) => (Isa::X64, true),
        (Some("arm64-array"), None) => (Isa::Arm64, true),
        _ => {
            return Err(format!(
                "{}\n{}\n{TRANSLATE_USAGE}",
                runner::USAGE,
                runner::AOT_USAGE
            ))
        }
    };
    let translate = if array {
        translate_array_into
    } else {
        translate_into
    };
    let mut stdin = io::stdin().lock();
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    let mut line = String::with_capacity(2 * MAX_INPUT + 2);
    let mut input = [0; MAX_INPUT];
    let mut output = [0; MAX_OUTPUT];
    for index in 1_u64.. {
        line.clear();
        let n = stdin
            .by_ref()
            .take((2 * MAX_INPUT + 3) as u64)
            .read_line(&mut line)
            .map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        let hex = line.strip_suffix('\n').unwrap_or(&line);
        let hex = hex.strip_suffix('\r').unwrap_or(hex);
        if hex.is_empty()
            || hex.len() > MAX_INPUT * 2
            || hex.len() & 1 != 0
            || !hex.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(format!(
                "line {index}: expected 1..={MAX_INPUT} bytes in hex"
            ));
        }
        let input = &mut input[..hex.len() / 2];
        for (i, byte) in input.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).map_err(|e| e.to_string())?;
        }
        let size =
            translate(source, input, &mut output).map_err(|e| format!("line {index}: {e:?}"))?;
        for byte in &output[..size] {
            write!(stdout, "{byte:02x}").map_err(|e| e.to_string())?;
        }
        writeln!(stdout).map_err(|e| e.to_string())?;
    }
    stdout.flush().map_err(|e| e.to_string())
}

fn main() -> std::process::ExitCode {
    if let Some(command) = std::env::args_os().nth(1) {
        if command == "aot" {
            return match runner::aot(std::env::args_os().skip(2)) {
                Ok(()) => std::process::ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("openbridge-isa: {e}");
                    std::process::ExitCode::from(125)
                }
            };
        }
        if command == "run" {
            return match runner::run(std::env::args_os().skip(2)) {
                Ok(status) => std::process::ExitCode::from(status),
                Err(e) => {
                    eprintln!("openbridge-isa: {e}");
                    std::process::ExitCode::from(125)
                }
            };
        }
        if command == "--help" || command == "-h" {
            println!(
                "{}\n{}\n{TRANSLATE_USAGE}",
                runner::USAGE,
                runner::AOT_USAGE
            );
            return std::process::ExitCode::SUCCESS;
        }
    }
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            std::process::ExitCode::FAILURE
        }
    }
}
