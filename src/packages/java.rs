use std::env;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::{Command, ExitStatus};

use serde::Deserialize;

use crate::packages::{Package, PackageContext, PackageFile, PackageSetting};
use crate::widgets::icons::Icon;

const FILE_EXTENSIONS: &[&str] = &["java"];
const COMPILER_HELPER: &str = include_str!("Helper.java");
const JAVA_CLASS: &str =
    "public class Main {\n\n    public static void main(String[] args) {\n\n    }\n}\n";

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Diagnostic {
    pub file: String,
    pub line: i64,
    pub column: i64,
    pub severity: String,
    pub message: String,
}

pub fn parse_diagnostics(stdout: &str) -> Result<Vec<Diagnostic>, serde_json::Error> {
    stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(serde_json::from_str)
        .collect()
}

pub struct JavaPackage {
    grammar: tree_sitter::Language,
    detected_toolchains: Vec<String>,
    active_pin: Option<String>,
    active_jdk_version: Option<String>,
    language_level: String,
}

#[derive(Debug)]
pub struct CompilationOutput {
    pub output_dir: PathBuf,
    pub stdout: String,
    pub stderr: String,
    pub status: ExitStatus,
    _temp_dir: tempfile::TempDir,
}

#[derive(Debug)]
pub enum JavaPackageError {
    Io(io::Error),
}

impl From<io::Error> for JavaPackageError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl std::fmt::Display for JavaPackageError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "Java compiler helper failed: {error}"),
        }
    }
}

impl std::error::Error for JavaPackageError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
        }
    }
}

pub fn compile_sources_with_java(
    java: &str,
    source_files: &[PathBuf],
) -> Result<CompilationOutput, JavaPackageError> {
    let temp_dir = tempfile::tempdir()?;
    let helper_path = temp_dir.path().join("Helper.java");
    let output_dir = temp_dir.path().join("classes");
    fs::write(&helper_path, COMPILER_HELPER)?;
    fs::create_dir(&output_dir)?;

    let output = Command::new(java)
        .arg(helper_path)
        .args(source_files)
        .arg(&output_dir)
        .output()?;

    Ok(CompilationOutput {
        output_dir,
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        status: output.status,
        _temp_dir: temp_dir,
    })
}

impl Default for JavaPackage {
    fn default() -> Self {
        let detected_toolchains = detect_toolchains();
        let active_toolchain =
            resolve_active_toolchain(&detected_toolchains, env::var_os("JAVA_HOME").as_deref());
        Self {
            grammar: tree_sitter_java::LANGUAGE.into(),
            detected_toolchains,
            active_pin: active_toolchain.as_ref().map(|toolchain| toolchain.path.clone()),
            active_jdk_version: active_toolchain.map(|toolchain| toolchain.version),
            language_level: "Automatic".to_string(),
        }
    }
}

impl Package for JavaPackage {
    fn id(&self) -> &str {
        "java"
    }

    fn file_extensions(&self) -> &[&str] {
        FILE_EXTENSIONS
    }

    fn grammar(&self) -> Option<&tree_sitter::Language> {
        Some(&self.grammar)
    }

    fn on_enable(&mut self, _ctx: &mut PackageContext) {}

    fn on_disable(&mut self, _ctx: &mut PackageContext) {}

    fn file_icon(&self) -> Icon {
        Icon::FileCode
    }

    fn settings(&self) -> Vec<PackageSetting> {
        vec![
            PackageSetting {
                label: "Detected toolchains",
                value: if self.detected_toolchains.is_empty() {
                    "None detected".to_string()
                } else {
                    self.detected_toolchains.join(", ")
                },
            },
            PackageSetting {
                label: "Active pin",
                value: self.active_pin.as_deref().unwrap_or("None").to_string(),
            },
            PackageSetting {
                label: "Language level",
                value: self.language_level.clone(),
            },
        ]
    }

    fn active_jdk_version(&self) -> Option<String> {
        self.active_jdk_version.clone()
    }

    fn compiler_executable(&self) -> Option<String> {
        self.active_pin.clone()
    }

    fn suggested_save_name(&self) -> Option<&str> {
        Some("Untitled.java")
    }

    fn new_file(&self, index: usize) -> Option<PackageFile> {
        Some(PackageFile {
            name: format!("Untitled-{index}.java"),
            contents: JAVA_CLASS.to_string(),
        })
    }
}

fn detect_toolchains() -> Vec<String> {
    let executable = if cfg!(windows) { "java.exe" } else { "java" };
    let compiler = if cfg!(windows) { "javac.exe" } else { "javac" };
    let mut candidates = Vec::<PathBuf>::new();
    if let Some(java_home) = env::var_os("JAVA_HOME") {
        candidates.push(PathBuf::from(java_home).join("bin").join(executable));
    }
    if let Some(path) = env::var_os("PATH") {
        candidates.extend(env::split_paths(&path).map(|directory| directory.join(executable)));
    }

    let mut detected = Vec::new();
    for candidate in candidates {
        let is_jdk = candidate
            .parent()
            .is_some_and(|directory| directory.join(compiler).is_file());
        if candidate.is_file() && is_jdk {
            let display = candidate.display().to_string();
            if !detected.contains(&display) {
                detected.push(display);
            }
        }
    }
    detected
}

struct ResolvedToolchain {
    path: String,
    version: String,
    version_order: Vec<u64>,
}

fn resolve_active_toolchain(
    discovered: &[String],
    java_home: Option<&std::ffi::OsStr>,
) -> Option<ResolvedToolchain> {
    let resolved = discovered
        .iter()
        .filter_map(|path| resolve_toolchain(path))
        .collect::<Vec<_>>();

    if let Some(java_home) = java_home {
        let java_home_bin = PathBuf::from(java_home).join("bin");
        if let Some(toolchain) = resolved.iter().find(|toolchain| {
            PathBuf::from(&toolchain.path)
                .parent()
                .is_some_and(|parent| parent == java_home_bin)
        }) {
            return Some(ResolvedToolchain {
                path: toolchain.path.clone(),
                version: toolchain.version.clone(),
                version_order: toolchain.version_order.clone(),
            });
        }
    }

    resolved.into_iter().max_by(|left, right| {
        left.version_order.cmp(&right.version_order)
    })
}

fn resolve_toolchain(path: &str) -> Option<ResolvedToolchain> {
    let java = PathBuf::from(path);
    let javac = java
        .parent()?
        .join(if cfg!(windows) { "javac.exe" } else { "javac" });
    let output = Command::new(javac).arg("-version").output().ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let (version, version_order) = parse_javac_version(&stdout)?;
    Some(ResolvedToolchain {
        path: path.to_string(),
        version,
        version_order,
    })
}

fn parse_javac_version(stdout: &str) -> Option<(String, Vec<u64>)> {
    let version = stdout
        .lines()
        .find_map(|line| line.trim().strip_prefix("javac "))
        .map(str::trim)?;
    let mut version_order = version
        .split(|character: char| !character.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .map(str::parse)
        .collect::<Result<Vec<u64>, _>>()
        .ok()?;
    if version_order.is_empty() {
        return None;
    }
    if version_order[0] == 1 && version_order.len() > 1 {
        version_order.remove(0);
    }
    Some((version.to_string(), version_order))
}

#[cfg(test)]
mod tests {
    use super::{JavaPackage, parse_javac_version};
    use crate::packages::Package;
    use std::fs;

    #[test]
    fn parses_javac_stdout_version() {
        assert_eq!(
            parse_javac_version("javac 21.0.5\n"),
            Some(("21.0.5".to_string(), vec![21, 0, 5]))
        );
    }

    #[test]
    fn default_active_pin_is_a_discovered_toolchain_with_a_version() {
        let package = JavaPackage::default();
        if package.detected_toolchains.is_empty() {
            return;
        }
        let active_pin = package.active_pin.as_ref().expect("a discovered JDK is active");
        assert!(package.detected_toolchains.contains(active_pin));
        assert!(package.active_jdk_version().is_some());
    }

    #[test]
    fn bundled_helper_compiles_a_valid_java_source() {
        let package = JavaPackage::default();
        let Some(java) = package.active_pin.as_deref() else {
            return;
        };

        let source_dir = tempfile::tempdir().expect("create source directory");
        let source = source_dir.path().join("Main.java");
        fs::write(
            &source,
            "public class Main { public static void main(String[] args) {} }\n",
        )
        .expect("write valid Java source");

        let output = super::compile_sources_with_java(java, &[source])
            .expect("invoke bundled compiler helper");

        assert!(output.status.success(), "{}", output.stderr);
        assert!(output.stdout.trim().is_empty(), "{}", output.stdout);
        assert!(output.output_dir.join("Main.class").is_file());
    }

    #[test]
    fn bundled_helper_reports_syntax_errors_without_compiling_the_unit() {
        let package = JavaPackage::default();
        let Some(java) = package.active_pin.as_deref() else {
            return;
        };

        let source_dir = tempfile::tempdir().expect("create source directory");
        let source = source_dir.path().join("Broken.java");
        fs::write(
            &source,
            "public class Broken { public static void main(String[] args) { int value = ; } }\n",
        )
        .expect("write invalid Java source");

        let output = super::compile_sources_with_java(java, &[source])
            .expect("invoke bundled compiler helper");
        let diagnostics = output.stdout.lines().collect::<Vec<_>>();

        assert_eq!(diagnostics.len(), 1, "{}", output.stdout);
        assert!(diagnostics[0].contains("\"file\":\""));
        assert!(diagnostics[0].contains("Broken.java"));
        assert!(diagnostics[0].contains("\"line\":1"));
        assert!(diagnostics[0].contains("\"severity\":\"ERROR\""));
        assert!(!output.output_dir.join("Broken.class").exists());
    }
}
