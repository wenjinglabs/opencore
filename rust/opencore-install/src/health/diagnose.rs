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
    let first_line_complete = if tail {
        let start = file.metadata().ok()?.len().saturating_sub(LOG_BYTES);
        file.seek(SeekFrom::Start(start)).ok()?;
        // A nonzero seek may have removed an identifier prefix. Without
        // reading outside the existing byte budget, do not trust that first
        // fragment for direct-buffer exception recognition.
        start == 0
    } else {
        true
    };
    let mut bytes = Vec::new();
    file.take(LOG_BYTES).read_to_end(&mut bytes).ok()?;
    // Any capped read may cut off suffix prose, including a latest.log
    // that grows after the metadata/seek. Do not trust a final fragment.
    let last_line_complete = bytes.len() < LOG_BYTES as usize || bytes.ends_with(b"\n");
    diagnose_with_boundaries(
        &String::from_utf8_lossy(&bytes),
        first_line_complete,
        last_line_complete,
    )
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

// Match only the standard HotSpot/JDK exception syntax, not a normal
// capacity log or an incomplete/bare message.
fn direct_count_prefix<'a>(text: &'a str, separator: &str) -> Option<&'a str> {
    // A Java long has at most 19 decimal digits. Never scan an arbitrary
    // malformed suffix searching for a number's delimiter.
    let len = text.bytes().take(20).take_while(u8::is_ascii_digit).count();
    if !(1..=19).contains(&len) {
        return None;
    }
    let (number, rest) = text.split_at(len);
    number.parse::<i64>().ok()?;
    rest.strip_prefix(separator)
}

fn direct_message_end(rest: &str) -> bool {
    // Log wrappers may close brackets/quotes or add terminal punctuation,
    // but arbitrary trailing prose does not describe the standard exception.
    rest.bytes().all(|b| {
        matches!(b, b' ' | b'\t' | b']' | b')' | b'}' | b'"' | b'\'' | b'.' | b',' | b';' | b':')
    })
}

fn direct_message(message: &str) -> bool {
    if let Some(rest) = message.strip_prefix("direct buffer memory") {
        return direct_message_end(rest);
    }
    let Some(rest) = message
        .strip_prefix("cannot reserve ")
        .and_then(|message| direct_count_prefix(message, " bytes of direct buffer memory"))
    else {
        return false;
    };
    // Some logs retain only the complete core wording. If allocation counters
    // are present, require the actual standard parenthesized long fields.
    if direct_message_end(rest) {
        return true;
    }
    rest.strip_prefix(" (allocated: ")
        .and_then(|suffix| direct_count_prefix(suffix, ", limit: "))
        .and_then(|suffix| direct_count_prefix(suffix, ")"))
        .is_some_and(direct_message_end)
}

fn direct_buffer_oom(text: &str) -> bool {
    text.lines().any(|line| {
        line.match_indices("outofmemoryerror:").any(|(offset, marker)| {
            // Accept a bare exception token or the exact java.lang class, at
            // a log delimiter or line start. A different dotted qualifier or
            // longer identifier must not be treated as this JDK class.
            let prefix = &line[..offset];
            let prefix = prefix.strip_suffix("java.lang.").unwrap_or(prefix);
            if !prefix.as_bytes().last().is_none_or(|b| {
                matches!(*b, b' ' | b'\t' | b'[' | b']' | b'(' | b')' | b'{' | b'}' | b':' | b'"' | b'\'' | b'=' | b',')
            }) {
                return false;
            }
            let message = line[offset + marker.len()..].trim_start_matches([' ', '\t']);
            direct_message(message)
        })
    })
}

/// Classify the last 64 KiB. Prefer specific causes over generic wrapper errors.
pub fn diagnose(log: &str) -> Option<Issue> {
    // The string API can receive an already capped tail. At the cap, only
    // an in-input newline can establish the first retained line boundary.
    diagnose_with_boundaries(log, log.len() < LOG_BYTES as usize, true)
}

fn diagnose_with_boundaries(
    log: &str,
    first_line_complete: bool,
    last_line_complete: bool,
) -> Option<Issue> {
    let mut offset = log.len().saturating_sub(LOG_BYTES as usize);
    while !log.is_char_boundary(offset) {
        offset += 1
    }
    let first_line_complete = if offset == 0 {
        first_line_complete
    } else {
        log.as_bytes()[offset - 1] == b'\n'
    };
    let text = log[offset..].to_ascii_lowercase();
    // Other diagnostics keep the identical bounded text, including the
    // historic partial lines. Only the stricter direct OOM match needs proven
    // boundaries where we know a byte cap may have cut the log.
    let direct_text = if first_line_complete {
        text.as_str()
    } else {
        text.split_once('\n').map_or("", |(_, rest)| rest)
    };
    let direct_text = if last_line_complete {
        direct_text
    } else {
        direct_text.rsplit_once('\n').map_or("", |(head, _)| head)
    };
    let contains = |s: &str| text.contains(s);
    let error = |code, msg| Some(Issue::error(code, msg));
    if contains("no space left on device") {
        return error("STORAGE_FULL", "Free space before retrying.");
    }
    if direct_buffer_oom(direct_text) {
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
    fn standard_direct_buffer_oom_variants_keep_existing_issue() {
        for log in [
            "java.lang.OutOfMemoryError: Direct buffer memory",
            "[main/ERROR]: Caused by: java.lang.OutOfMemoryError: Direct buffer memory\r\n\tat java.nio.Bits.reserveMemory(Bits.java:695)",
            "OutOfMemoryError: Cannot reserve 123 bytes of direct buffer memory",
            "Caused by: java.lang.OutOfMemoryError: Cannot reserve 1048576 bytes of direct buffer memory (allocated: 4194304, limit: 4194304)",
            "[ERROR] java.lang.OutOfMemoryError:\tCannot reserve 9223372036854775807 bytes of direct buffer memory",
            "java.lang.OutOfMemoryError: Cannot reserve 0 bytes of direct buffer memory",
            "[ERROR: java.lang.OutOfMemoryError: Direct buffer memory]",
            "[ERROR: java.lang.OutOfMemoryError: Cannot reserve 123 bytes of direct buffer memory (allocated: 456, limit: 789)]",
            "Caused by: java.lang.OutOfMemoryError: Cannot reserve 0 bytes of direct buffer memory (allocated: 0, limit: 9223372036854775807)",
        ] {
            let issue = diagnose(&format!("--accessToken synthetic-token\n{log}")).unwrap();
            assert_eq!(issue.code, "DIRECT_MEMORY");
            assert_eq!(
                issue.detail,
                "Direct buffer memory exhausted. Reduce native buffer use and check the direct memory limit."
            );
        }
        let valid = "java.lang.OutOfMemoryError: Direct buffer memory";
        let heap = "java.lang.OutOfMemoryError: Java heap space";
        assert_eq!(diagnose(&format!("{heap}\n{valid}")).unwrap().code, "DIRECT_MEMORY");
        assert_eq!(
            diagnose(&format!("{valid}\nNo space left on device"))
                .unwrap()
                .code,
            "STORAGE_FULL"
        );
    }

    #[test]
    fn non_error_direct_buffer_logs_do_not_mask_real_diagnoses() {
        let benign = [
            "INFO: configured 1048576 bytes of direct buffer memory",
            "INFO: Cannot reserve 1048576 bytes of direct buffer memory (dry-run advice)",
            "Cannot reserve 1048576 bytes of direct buffer memory (allocated: 4194304, limit: 4194304)",
            "OutOfMemoryError: allocation failed\nCannot reserve 123 bytes of direct buffer memory",
            "OutOfMemoryError: Cannot reserve\n123 bytes of direct buffer memory",
            "NotOutOfMemoryError: Direct buffer memory",
            "Custom_OutOfMemoryError: Direct buffer memory",
            "OutOfMemoryError: Direct buffer memorypool",
            "OutOfMemoryError: Cannot reserve 123 bytes of direct buffer memorypool",
            "OutOfMemoryError: Cannot reserve -1 bytes of direct buffer memory",
            "OutOfMemoryError: Cannot reserve 9223372036854775808 bytes of direct buffer memory",
            "OutOfMemoryError: Cannot reserve 99999999999999999999 bytes of direct buffer memory",
            "OutOfMemoryError: Cannot reserve +123 bytes of direct buffer memory",
            "OutOfMemoryError: Cannot reserve 0x100 bytes of direct buffer memory",
            "OutOfMemoryError: Cannot reserve １２３ bytes of direct buffer memory",
            "OutOfMemoryError: Cannot reserve  bytes of direct buffer memory",
            "com.example.OutOfMemoryError: Direct buffer memory",
            "com.example.java.lang.OutOfMemoryError: Direct buffer memory",
            "Notjava.lang.OutOfMemoryError: Direct buffer memory",
            ".OutOfMemoryError: Direct buffer memory",
            "java.lang.OutOfMemoryError: Direct buffer memory policy is not enabled",
            "java.lang.OutOfMemoryError: Direct buffer memory. Policy is not enabled",
            "java.lang.OutOfMemoryError: Cannot reserve 123 bytes of direct buffer memory if budget exceeded",
            "java.lang.OutOfMemoryError: Cannot reserve 123 bytes of direct buffer memory (example)",
            "java.lang.OutOfMemoryError: Cannot reserve 123 bytes of direct buffer memory (allocated: 5, limit: 6) extra advice",
            "java.lang.OutOfMemoryError: Cannot reserve 123 bytes of direct buffer memory (allocated: -1, limit: 6)",
            "java.lang.OutOfMemoryError: Cannot reserve 123 bytes of direct buffer memory (allocated: 5, limit: 9223372036854775808)",
            "java.lang.OutOfMemoryError: Cannot reserve 123 bytes of direct buffer memory (allocated: invalid, limit: 6)",
            "java.lang.OutOfMemoryError: Cannot reserve 123 bytes of direct buffer memory (allocated: 5, limit: 6",
            "java.lang.OutOfMemoryError: Cannot reserve 123 bytes of direct buffer memory (allocated: 5)",
            "java.lang.OutOfMemoryError: Cannot reserve 123 bytes of direct buffer memory (allocated: 5, limit: 6, other: 7)",
        ];
        let causes = [
            ("java.lang.OutOfMemoryError: Java heap space", "JAVA_HEAP"),
            ("java.lang.OutOfMemoryError: Metaspace", "METASPACE"),
            ("OutOfMemoryError: unable to create native thread", "NATIVE_MEMORY"),
            ("java.lang.UnsupportedClassVersionError: demo", "JAVA_VERSION"),
            ("JNI_CreateJavaVM failed: -2", "JVM_INIT"),
        ];
        for log in benign {
            assert_eq!(diagnose(log), None);
            for (cause, code) in causes {
                let output = diagnose(&format!("{log}\n{cause}")).unwrap();
                assert_eq!(output.code, code);
            }
        }
        let malformed = "OutOfMemoryError: Cannot reserve 1 bytes of direct buffer memory (allocated: ";
        let log = format!(
            "{}\nOutOfMemoryError: Java heap space",
            malformed.repeat(800)
        );
        assert_eq!(diagnose(&log).unwrap().code, "JAVA_HEAP");
    }

    #[test]
    fn direct_buffer_match_respects_tail_and_utf8_boundaries() {
        let suffix = " bytes of direct buffer memory (allocated: 4194304, limit: 4194304)\n";
        let tail = format!(
            "{suffix}{}",
            "x".repeat(LOG_BYTES as usize - suffix.len())
        );
        assert_eq!(
            diagnose(&format!("OutOfMemoryError: Cannot reserve 123{tail}")),
            None
        );

        let earlier = format!(
            "OutOfMemoryError: Direct buffer memory\n{}\nOutOfMemoryError: Java heap space",
            "x".repeat(LOG_BYTES as usize)
        );
        assert_eq!(diagnose(&earlier).unwrap().code, "JAVA_HEAP");

        let prefix = "测".repeat(22000);
        let mut valid = "\nCaused by: java.lang.OutOfMemoryError: Cannot reserve 123 bytes of direct buffer memory".to_string();
        while (prefix.len() + valid.len() - LOG_BYTES as usize) % 3 == 0 {
            valid.push(' ');
        }
        // The raw byte cutoff lies in a multibyte character, before a complete
        // direct-buffer exception that remains visible in the diagnosis tail.
        let log = format!("{prefix}{valid}");
        assert!(!log.is_char_boundary(log.len() - LOG_BYTES as usize));
        assert_eq!(diagnose(&log).unwrap().code, "DIRECT_MEMORY");
    }

    #[test]
    fn direct_buffer_first_fragment_needs_proven_boundary() {
        let fragment = "OutOfMemoryError: Direct buffer memory\n";
        let tail = format!(
            "{fragment}{}",
            "x".repeat(LOG_BYTES as usize - fragment.len())
        );
        assert_eq!(tail.len(), LOG_BYTES as usize);
        // An already capped public tail can have lost the initial "Not".
        assert_eq!(diagnose(&tail), None);
        assert_eq!(diagnose(&format!("Not{tail}")), None);
        // A newline immediately before the known in-input byte cut proves
        // that the same first line is complete.
        assert_eq!(
            diagnose(&format!("previous line\n{tail}")).unwrap().code,
            "DIRECT_MEMORY"
        );

        let real = "OutOfMemoryError: Java heap space\n";
        let tail = format!(
            "{fragment}{real}{}",
            "x".repeat(LOG_BYTES as usize - fragment.len() - real.len())
        );
        assert_eq!(diagnose(&format!("Not{tail}")).unwrap().code, "JAVA_HEAP");
        assert_eq!(
            // A full, ordinary short caller log still accepts its first line.
            diagnose(fragment).unwrap().code,
            "DIRECT_MEMORY"
        );
    }

    #[test]
    fn direct_buffer_file_cutoffs_do_not_change_other_classifiers() {
        let stage = repair::Stage::new(&std::env::temp_dir()).unwrap();
        let game = stage.0.canonicalize().unwrap();
        fs::create_dir(game.join("logs")).unwrap();
        let path = game.join("logs/latest.log");
        let direct = "OutOfMemoryError: Direct buffer memory\n";
        let heap = "OutOfMemoryError: Java heap space\n";
        let diagnostic = || diagnose_last(&game, "direct-test", Some(&game));
        fs::write(&path, direct).unwrap();
        assert_eq!(diagnostic().unwrap().code, "DIRECT_MEMORY");

        // An ordinary short, unterminated exception is still complete enough
        // to classify. At exactly the read cap we cannot distinguish a
        // complete final line from a still-growing line's clipped suffix.
        let no_newline = direct.trim_end();
        fs::write(&path, no_newline).unwrap();
        assert_eq!(diagnostic().unwrap().code, "DIRECT_MEMORY");
        let capped = format!(
            "{}\n{heap}{no_newline}",
            "x".repeat(LOG_BYTES as usize - 1 - heap.len() - no_newline.len())
        );
        assert_eq!(capped.len(), LOG_BYTES as usize);
        fs::write(&path, capped).unwrap();
        assert_eq!(diagnostic().unwrap().code, "JAVA_HEAP");

        // A terminated last line in a capped read has a proven boundary.
        let capped = format!(
            "{}\n{heap}{direct}",
            "x".repeat(LOG_BYTES as usize - 1 - heap.len() - direct.len())
        );
        assert_eq!(capped.len(), LOG_BYTES as usize);
        fs::write(&path, capped).unwrap();
        assert_eq!(diagnostic().unwrap().code, "DIRECT_MEMORY");

        let tail = format!(
            "{direct}{heap}{}",
            "x".repeat(LOG_BYTES as usize - direct.len() - heap.len())
        );
        fs::write(&path, format!("Not{tail}")).unwrap();
        assert_eq!(diagnostic().unwrap().code, "JAVA_HEAP");

        // No proof for the first fragment, but the next complete line still
        // supports a real direct-buffer diagnosis.
        let tail = format!(
            "{direct}{direct}{}",
            "x".repeat(LOG_BYTES as usize - 2 * direct.len())
        );
        fs::write(&path, format!("Not{tail}")).unwrap();
        assert_eq!(diagnostic().unwrap().code, "DIRECT_MEMORY");

        // A capped crash-report head could cut off non-standard suffix prose.
        fs::remove_file(&path).unwrap();
        fs::create_dir(game.join("crash-reports")).unwrap();
        let direct = "OutOfMemoryError: Direct buffer memory";
        let head = format!(
            "{}\n{heap}{direct}",
            "x".repeat(LOG_BYTES as usize - 1 - heap.len() - direct.len())
        );
        assert_eq!(head.len(), LOG_BYTES as usize);
        fs::write(
            game.join("crash-reports/crash-direct.txt"),
            format!("{head} policy is not enabled"),
        )
        .unwrap();
        assert_eq!(diagnostic().unwrap().code, "JAVA_HEAP");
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
