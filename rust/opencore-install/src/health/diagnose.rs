use super::{repair, Issue};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const LOG_BYTES: u64 = 64 * 1024;

/// For a host that observed an abnormal game-process exit. Never attribute an
/// older crash report to a newer session or scan all historical logs.
pub fn diagnose_last(root: &Path, id: &str, game: Option<&Path>) -> Option<Issue> {
    if crate::validate_instance_id(id).is_err() || !repair::safe_path(id) {
        return None;
    }
    let default_game = root.join("instances").join(id).join(".minecraft");
    if game.is_none() {
        repair::regular(root, &format!("instances/{id}/instance.json")).ok()?;
    }
    let game = game.unwrap_or(&default_game);
    if !game.is_absolute() || !game.symlink_metadata().ok()?.is_dir() {
        return None;
    }
    let latest = "logs/latest.log";
    let mut candidate = repair::regular(game, latest)
        .ok()
        .and_then(|m| m.modified().ok())
        .map(|time| (time, game.join(latest), true));
    for (folder, prefix, suffix) in [
        ("crash-reports", "crash-", ".txt"),
        ("", "hs_err_pid", ".log"),
    ] {
        let dir = game.join(folder);
        if !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            continue;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.take(512).flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if !name.starts_with(prefix) || !name.ends_with(suffix) {
                continue;
            }
            let Ok(meta) = entry.path().symlink_metadata() else {
                continue;
            };
            let Ok(time) = meta.modified() else {
                continue;
            };
            if meta.is_file() && candidate.as_ref().is_none_or(|(t, _, _)| time >= *t) {
                candidate = Some((time, entry.path(), false));
            }
        }
    }
    let (_, path, tail) = candidate?;
    let mut file = File::open(path).ok()?;
    if tail {
        let start = file.metadata().ok()?.len().saturating_sub(LOG_BYTES);
        file.seek(SeekFrom::Start(start)).ok()?;
    }
    let mut bytes = Vec::new();
    file.take(LOG_BYTES).read_to_end(&mut bytes).ok()?;
    diagnose(&String::from_utf8_lossy(&bytes))
}

// Keep returned messages independent of the raw log. In particular, stack
// traces and launch arguments can contain account tokens or local paths.
fn identifier(text: &str) -> Option<&str> {
    let id = text
        .split([' ', ':', ')', '\'', '"', ',', '\n', '\r'])
        .next()?;
    (id.len() <= 64
        && !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-'))
    .then_some(id)
}

/// Classify the last 64 KiB. Prefer specific causes over generic wrapper errors.
pub fn diagnose(log: &str) -> Option<Issue> {
    let mut offset = log.len().saturating_sub(LOG_BYTES as usize);
    while !log.is_char_boundary(offset) {
        offset += 1
    }
    let text = log[offset..].to_ascii_lowercase();
    let contains = |s: &str| text.contains(s);
    let error = |code, msg| Some(Issue::error(code, msg));
    if contains("no space left on device") {
        return error("STORAGE_FULL", "Free space before retrying.");
    }
    if contains("outofmemoryerror: direct buffer") || contains("bytes of direct buffer memory") {
        return error("DIRECT_MEMORY","Direct buffer memory exhausted. Reduce native buffer use and check the direct memory limit.");
    }
    if contains("outofmemoryerror: metaspace") {
        return error(
            "METASPACE",
            "Check the JVM metaspace limit and the number of loaded mods.",
        );
    }
    if contains("unable to create native thread")
        || contains("native memory allocation (malloc) failed")
        || contains("native memory allocation (mmap) failed")
        || contains("could not reserve enough space for object heap")
        || contains("pthread_create for jvm thread failed")
    {
        return error("NATIVE_MEMORY","Free device memory or reduce worker threads. Increasing the Java heap can make this worse.");
    }
    if contains("outofmemoryerror: java heap space") || contains("gc overhead limit exceeded") {
        return error(
            "JAVA_HEAP",
            "Check heap headroom and reduce the mod or resource pack load.",
        );
    }
    if contains("unsupportedclassversionerror") || contains("unsupported class file major version")
    {
        return error(
            "JAVA_VERSION",
            "Check the required Java version and loader support for this class file version.",
        );
    }
    if contains("duplicate mods found")
        || contains("duplicate mod id")
        || contains("duplicatemodsexception")
    {
        return error(
            "DUPLICATE_MOD",
            "Check for multiple versions of the same mod ID.",
        );
    }
    for line in text.lines().rev() {
        if line.contains("mod '") {
            let id = line.split_once("' (").and_then(|(_, s)| identifier(s));
            let dependency = line
                .split_once("of mod '")
                .and_then(|(_, s)| s.split_once("' ("))
                .and_then(|(_, s)| identifier(s));
            if line.contains("is incompatible with")
                || line.contains(" breaks ")
                || line.contains(" conflicts with ")
            {
                return Some(Issue::error(
                    "MOD_CONFLICT",
                    &format!(
                        "Check incompatible versions of {} and {}.",
                        id.unwrap_or("the reported mod"),
                        dependency.unwrap_or("the conflicting mod")
                    ),
                ));
            }
            if line.contains("requires ")
                && (line.contains("missing")
                    || line.contains("only the wrong version")
                    || line.contains("wrong version is present"))
            {
                return Some(Issue::error(
                    "MOD_DEPENDENCY",
                    &format!(
                        "{} requires a compatible version of {}.",
                        id.unwrap_or("A mod"),
                        dependency.unwrap_or("a missing dependency")
                    ),
                ));
            }
        }
    }
    if contains("missing or unsupported mandatory dependencies") || contains("missingmodsexception")
    {
        return error(
            "MOD_DEPENDENCY",
            "Install the required dependency versions reported by the mod loader.",
        );
    }
    if contains("incompatible mods found")
        || contains("mod resolution encountered an incompatible mod set")
    {
        return error(
            "MOD_INCOMPATIBLE",
            "Check loader versions, required dependencies and incompatible mods.",
        );
    }
    if let Some(id) = text
        .lines()
        .rev()
        .filter(|line| line.contains("failed"))
        .find_map(|line| {
            line.split_once("mixin apply for mod ")
                .and_then(|(_, s)| identifier(s))
        })
    {
        return Some(Issue::error(
            "MIXIN_FAILURE",
            &format!("Check {id} against the game and loader versions."),
        ));
    }
    if contains("mixinapplyerror")
        || contains("mixintransformererror")
        || contains("invalidmixinexception")
        || contains("mixin apply failed")
    {
        return error(
            "MIXIN_FAILURE",
            "Check the mod named by the failing mixin against this game and loader version.",
        );
    }
    if contains("org.lwjgl.lwjglexception")
        || contains("glfw error 65542")
        || contains("glfw error 65543")
        || contains("failed to create opengl context")
        || contains("egl_bad_match")
        || contains("egl_bad_config")
    {
        return error(
            "RENDERER_INIT",
            "Check the renderer pack, OpenGL support and active shaders.",
        );
    }
    // The Java sound backend can log a handled probe before falling back to another provider.
    if text.lines().any(|line| {
        line.contains("unsatisfiedlinkerror")
            && !(line.contains("[stdout]") && line.contains("couldn't load library jsound"))
    }) || contains("dlopen failed:")
        || contains("dlopen libjvm failed")
        || contains("dlsym jni_createjavavm failed")
    {
        return error(
            "NATIVE_LIBRARY",
            "Verify runtime libraries and the device ABI.",
        );
    }
    if contains("jni_createjavavm failed:") || contains("unrecognized vm option") {
        return error(
            "JVM_INIT",
            "Verify the JRE pack and remove unsupported JVM options.",
        );
    }
    if contains("zipexception:") || contains("invalid or corrupt jarfile") {
        return error(
            "JAR_CORRUPT",
            "Verify installed libraries and mod archives.",
        );
    }
    if contains("noclassdeffounderror:")
        || contains("classnotfoundexception:")
        || contains("could not find or load main class")
        || contains("findclass/loadclass failed:")
        || contains("getstaticmethodid main([ljava/lang/string;)v failed")
    {
        return error(
            "CLASS_MISSING",
            "Verify the classpath, loader and required mod dependencies.",
        );
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn optional_sound_probe_does_not_explain_an_unrelated_exit() {
        let probe =
            "[INFO] [STDOUT]: Couldn't load library jsound: UnsatisfiedLinkError: no jsound";
        assert!(diagnose(probe).is_none());
        let log = format!("{probe}\nCaused by: java.lang.UnsatisfiedLinkError: missing library");
        assert_eq!(diagnose(&log).unwrap().code, "NATIVE_LIBRARY");
    }

    #[test]
    fn causes_take_priority_and_output_does_not_copy_arguments() {
        let secret = "--accessToken testing-secret";
        for (log, code) in [
            ("java.lang.OutOfMemoryError: Java heap space", "JAVA_HEAP"),
            (
                "OutOfMemoryError: Cannot reserve 123 bytes of direct buffer memory",
                "DIRECT_MEMORY",
            ),
            ("java.lang.OutOfMemoryError: Metaspace", "METASPACE"),
            (
                "OutOfMemoryError: unable to create native thread",
                "NATIVE_MEMORY",
            ),
            (
                "java.lang.UnsupportedClassVersionError: demo",
                "JAVA_VERSION",
            ),
            ("GLFW error 65542: GL", "RENDERER_INIT"),
            (
                "Missing or unsupported mandatory dependencies:",
                "MOD_DEPENDENCY",
            ),
            (
                "org.spongepowered.asm.mixin.throwables.MixinApplyError: failed",
                "MIXIN_FAILURE",
            ),
            ("Duplicate mods found", "DUPLICATE_MOD"),
            ("dlopen failed: missing.so", "NATIVE_LIBRARY"),
            ("dlopen libjvm failed from home", "NATIVE_LIBRARY"),
            ("JNI_CreateJavaVM failed: -2", "JVM_INIT"),
            ("No space left on device", "STORAGE_FULL"),
            ("Incompatible mods found!", "MOD_INCOMPATIBLE"),
            (
                "Mod 'Sky' (sky) is incompatible with any version of mod 'Rain' (rain)",
                "MOD_CONFLICT",
            ),
            (
                "java.util.zip.ZipException: zip END header not found",
                "JAR_CORRUPT",
            ),
        ] {
            let output = diagnose(&format!(
                "{secret}\nNoClassDefFoundError: wrapper\nCaused by: {log}"
            ))
            .unwrap();
            assert_eq!(output.code, code);
            assert!(!output.detail.contains("secret"));
        }
        let log = "Mod 'Sky' (sky) 1 requires version 2 of mod 'Cloud' (cloud), which is missing!";
        let issue = diagnose(log).unwrap();
        assert!(issue.detail.contains("sky") && issue.detail.contains("cloud"));
        assert_eq!(issue.code, "MOD_DEPENDENCY");
        assert_eq!(diagnose("JVM exited with code 1"), None);
        let conflict =
            diagnose("Mod 'Sky' (sky) is incompatible with any version of mod 'Rain' (rain)")
                .unwrap();
        assert!(conflict.detail.contains("sky") && conflict.detail.contains("rain"));
        let mixin = diagnose("Mixin apply for mod test_mod failed test.mixins.json").unwrap();
        assert!(mixin.detail.contains("test_mod"));
        assert_eq!(
            diagnose("FindClass/loadClass failed: game").unwrap().code,
            "CLASS_MISSING"
        );
        assert_eq!(diagnose("Mixin apply for mod demo succeeded"), None);
        assert_eq!(
            diagnose(&format!(
                "NoClassDefFoundError: early{}",
                "测".repeat(22000)
            )),
            None
        );
    }
}
