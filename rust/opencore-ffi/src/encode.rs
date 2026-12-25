//! Flat string encodings consumed by the Kotlin shell.

use opencore_engine::{InstanceSummary, LaunchPlan, PreparedInstall};

/// Encodes a [`LaunchPlan`] as a flat string array decoded by the Kotlin shell.
pub fn encode_plan(plan: &LaunchPlan) -> Vec<String> {
    let mut out = vec![
        plan.java_binary.clone(),
        plan.main_class.clone(),
        plan.classpath_arg.clone(),
        plan.game_directory.clone(),
        plan.jvm_args.len().to_string(),
    ];
    out.extend(plan.jvm_args.iter().cloned());
    out.push(plan.game_args.len().to_string());
    out.extend(plan.game_args.iter().cloned());
    out.push(plan.env.len().to_string());
    for (key, value) in &plan.env {
        out.push(format!("{key}={value}"));
    }
    out
}

/// Encodes a [`PreparedInstall`] as a flat string array decoded by the Kotlin shell.
pub fn encode_prepared_install(prepared: &PreparedInstall) -> Vec<String> {
    let mut out = vec![
        prepared.version_id.clone(),
        prepared.instance_dir.clone(),
        prepared.java_binary.clone(),
        prepared.working_dir.clone(),
        prepared.pending_processors.len().to_string(),
    ];
    for proc in &prepared.pending_processors {
        out.push(proc.main_class.clone());
        out.push(proc.classpath.len().to_string());
        for cp in &proc.classpath {
            out.push(cp.to_string_lossy().into_owned());
        }
        out.push(proc.args.len().to_string());
        out.extend(proc.args.iter().cloned());
    }
    out
}

/// Encodes an [`InstanceSummary`] as a unit-separator delimited record.
pub fn encode_instance(summary: &InstanceSummary) -> String {
    format!(
        "{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}",
        summary.id,
        summary.name,
        summary.mc_version,
        summary.loader.clone().unwrap_or_default(),
        summary.loader_version.clone().unwrap_or_default(),
        summary.directory
    )
}
