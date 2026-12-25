//! Forge/NeoForge installer processor execution and output verification.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use opencore_loaders::ResolvedProcessor;
use opencore_mrpack::sha1_file_hex;
use opencore_orchestrator_types::OrchestratorError;

/// Executes a resolved Forge/NeoForge installer processor.
pub trait ProcessorRunner {
    fn run(&self, processor: &ResolvedProcessor) -> Result<(), OrchestratorError>;
}

/// Host/device processor runner invoking an external `java` binary via [`Command`].
#[derive(Debug, Clone)]
pub struct CommandProcessorRunner {
    pub java_binary: PathBuf,
}

impl ProcessorRunner for CommandProcessorRunner {
    fn run(&self, processor: &ResolvedProcessor) -> Result<(), OrchestratorError> {
        let sep = if cfg!(windows) { ";" } else { ":" };
        let cp = processor
            .classpath
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(sep);
        let output = Command::new(&self.java_binary)
            .arg("-cp")
            .arg(&cp)
            .arg(&processor.main_class)
            .args(&processor.args)
            .output()
            .map_err(|err| {
                OrchestratorError::Processor(format!(
                    "failed to spawn {} for {}: {err}",
                    self.java_binary.display(),
                    processor.main_class
                ))
            })?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            return Err(OrchestratorError::Processor(format!(
                "processor {} exited with {}: {} {}",
                processor.main_class,
                output.status,
                stderr.trim(),
                stdout.trim()
            )));
        }
        Ok(())
    }
}

pub fn run_forge_processors(
    processors: &[ResolvedProcessor],
    runner: &dyn ProcessorRunner,
) -> Result<usize, OrchestratorError> {
    let mut executed = 0usize;
    for processor in processors {
        if !processor.outputs.is_empty() && all_outputs_match(&processor.outputs)? {
            continue;
        }
        for output_path in processor.outputs.keys() {
            if let Some(parent) = output_path.parent() {
                fs::create_dir_all(parent)?;
            }
        }
        runner.run(processor)?;
        for (output_path, expected_sha1) in &processor.outputs {
            if !output_path.is_file() {
                return Err(OrchestratorError::Processor(format!(
                    "processor {} did not produce expected output {}",
                    processor.main_class,
                    output_path.display()
                )));
            }
            if !expected_sha1.is_empty() {
                let actual = sha1_file_hex(output_path)?;
                if !actual.eq_ignore_ascii_case(expected_sha1) {
                    return Err(OrchestratorError::Processor(format!(
                        "processor {} output {} sha1 mismatch: expected {expected_sha1}, got {actual}",
                        processor.main_class,
                        output_path.display()
                    )));
                }
            }
        }
        executed += 1;
    }
    Ok(executed)
}

pub fn all_outputs_match(
    outputs: &std::collections::BTreeMap<PathBuf, String>,
) -> Result<bool, OrchestratorError> {
    for (path, expected_sha1) in outputs {
        if !path.is_file() {
            return Ok(false);
        }
        if !expected_sha1.is_empty() {
            let actual = sha1_file_hex(path)?;
            if !actual.eq_ignore_ascii_case(expected_sha1) {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

pub fn finalize_forge_processors(instance_dir: &Path) -> Result<(), OrchestratorError> {
    let installer_dir = instance_dir.join(".installer");
    let expected_file = installer_dir.join("expected-outputs.json");
    if expected_file.is_file() {
        let json = fs::read_to_string(&expected_file)?;
        let expected: std::collections::BTreeMap<String, String> = serde_json::from_str(&json)?;
        for (path_str, expected_sha1) in expected {
            let path = Path::new(&path_str);
            if !path.is_file() {
                return Err(OrchestratorError::Processor(format!(
                    "Forge processor did not produce expected output {}",
                    path.display()
                )));
            }
            if !expected_sha1.is_empty() {
                let actual = sha1_file_hex(path)?;
                if !actual.eq_ignore_ascii_case(&expected_sha1) {
                    return Err(OrchestratorError::Processor(format!(
                        "Forge processor output {} sha1 mismatch: expected {expected_sha1}, got {actual}",
                        path.display()
                    )));
                }
            }
        }
    }
    let pending_instance = installer_dir.join("pending-instance.json");
    if pending_instance.is_file() {
        fs::rename(&pending_instance, instance_dir.join("instance.json"))?;
    }
    let _ = fs::remove_dir_all(&installer_dir);
    Ok(())
}
