mod java;
mod java_flow;

use std::path::Path;

use crate::highlight::{self, Settings, Theme};
use crate::widgets::icons::Icon;

#[cfg(test)]
pub use java::JavaPackage;
pub use java::{
    CompilationOutput, Diagnostic, DiagnosticPhase, compile_sources_with_java, java_file_template,
    parse_diagnostics,
};

pub struct PackageContext;

pub struct PackageFile {
    pub name: String,
    pub contents: String,
}

pub struct PackageSetting {
    pub label: &'static str,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionKind {
    Keyword,
    Method,
    Type,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionSuggestion {
    pub label: String,
    pub insert_text: String,
    pub kind: CompletionKind,
}

/// Role a node plays in a derived control-flow graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowNodeKind {
    Entry,
    Exit,
    Statement,
    Branch,
    Loop,
    Return,
    Throw,
    Try,
    Switch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowNode {
    pub id: usize,
    pub label: String,
    pub kind: FlowNodeKind,
    /// 1-based line in the source file.
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowEdge {
    pub from: usize,
    pub to: usize,
    /// Optional edge annotation such as `true`, `false` or a `case` label.
    pub label: Option<String>,
}

/// Control-flow graph derived from a single method or constructor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MethodFlow {
    pub name: String,
    /// 1-based line where the declaration starts.
    pub line: usize,
    pub nodes: Vec<FlowNode>,
    pub edges: Vec<FlowEdge>,
}

pub trait Package {
    fn id(&self) -> &str;
    fn file_extensions(&self) -> &[&str];
    fn grammar(&self) -> Option<&tree_sitter::Language>;
    fn on_enable(&mut self, ctx: &mut PackageContext);
    fn on_disable(&mut self, ctx: &mut PackageContext);

    fn file_icon(&self) -> Icon {
        Icon::File
    }

    fn settings(&self) -> Vec<PackageSetting> {
        Vec::new()
    }

    fn active_jdk_version(&self) -> Option<String> {
        None
    }

    fn compiler_executable(&self) -> Option<String> {
        None
    }

    fn detected_toolchains(&self) -> Vec<String> {
        Vec::new()
    }

    fn active_toolchain(&self) -> Option<String> {
        None
    }

    fn select_toolchain(&mut self, _path: &str) -> bool {
        false
    }

    fn suggested_save_name(&self) -> Option<&str> {
        None
    }

    fn new_file(&self, _index: usize) -> Option<PackageFile> {
        None
    }

    fn completions(
        &self,
        _source: &str,
        _prefix: &str,
        _cursor_offset: usize,
    ) -> Vec<CompletionSuggestion> {
        Vec::new()
    }

    fn diagnostics(&self, _source: &str, _file: &str) -> Vec<Diagnostic> {
        Vec::new()
    }

    /// Derived control-flow graphs for every method and constructor in the
    /// source. Purely derived from the syntax tree; never authored by hand.
    fn flowgraphs(&self, _source: &str, _file: &str) -> Vec<MethodFlow> {
        Vec::new()
    }
}

pub struct RegisteredPackage {
    pub name: &'static str,
    pub description: &'static str,
    pub package: Box<dyn Package>,
    pub enabled: bool,
}

#[derive(Default)]
pub struct PackageRegistry {
    entries: Vec<RegisteredPackage>,
}

impl PackageRegistry {
    pub fn with_java() -> Self {
        let package: Box<dyn Package> = Box::new(java::JavaPackage::default());
        debug_assert!(package.grammar().is_some());
        Self {
            entries: vec![RegisteredPackage {
                name: "Java",
                description: "Java language support",
                package,
                enabled: true,
            }],
        }
    }

    pub fn entries(&self) -> &[RegisteredPackage] {
        &self.entries
    }

    pub fn enabled_entries(&self) -> impl Iterator<Item = &RegisteredPackage> {
        self.entries.iter().filter(|entry| entry.enabled)
    }

    pub fn is_enabled(&self, id: &str) -> bool {
        self.entries
            .iter()
            .find(|entry| entry.package.id() == id)
            .is_some_and(|entry| entry.enabled)
    }

    pub fn active_jdk_version(&self, id: &str) -> Option<String> {
        self.enabled_entries()
            .find(|entry| entry.package.id() == id)
            .and_then(|entry| entry.package.active_jdk_version())
    }

    pub fn compiler_executable(&self, id: &str) -> Option<String> {
        self.enabled_entries()
            .find(|entry| entry.package.id() == id)
            .and_then(|entry| entry.package.compiler_executable())
    }

    pub fn detected_toolchains(&self, id: &str) -> Vec<String> {
        self.entries
            .iter()
            .find(|entry| entry.package.id() == id)
            .map(|entry| entry.package.detected_toolchains())
            .unwrap_or_default()
    }

    pub fn active_toolchain(&self, id: &str) -> Option<String> {
        self.entries
            .iter()
            .find(|entry| entry.package.id() == id)
            .and_then(|entry| entry.package.active_toolchain())
    }

    pub fn select_toolchain(&mut self, id: &str, path: &str) -> bool {
        self.entries
            .iter_mut()
            .find(|entry| entry.package.id() == id)
            .is_some_and(|entry| entry.package.select_toolchain(path))
    }

    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> bool {
        let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| entry.package.id() == id)
        else {
            return false;
        };

        if entry.enabled != enabled {
            let mut context = PackageContext;
            if enabled {
                entry.package.on_enable(&mut context);
            } else {
                entry.package.on_disable(&mut context);
            }
            entry.enabled = enabled;
        }
        true
    }

    pub fn supports_path(&self, path: &Path) -> bool {
        let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
            return false;
        };
        self.entries.iter().any(|entry| {
            entry.enabled
                && entry
                    .package
                    .file_extensions()
                    .iter()
                    .any(|supported| supported.eq_ignore_ascii_case(extension))
        })
    }

    pub fn settings_for_path(&self, path: &Path) -> Settings {
        if self.supports_path(path) {
            Settings {
                theme: Theme::Base16Ocean,
                token: path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .unwrap_or("txt")
                    .to_ascii_lowercase(),
            }
        } else {
            highlight::settings_for_path(path)
        }
    }

    pub fn file_icon(&self, name: &str) -> Icon {
        let Some(extension) = Path::new(name)
            .extension()
            .and_then(|extension| extension.to_str())
        else {
            return crate::widgets::icons::file_icon(name);
        };
        self.entries
            .iter()
            .find(|entry| {
                entry.enabled
                    && entry
                        .package
                        .file_extensions()
                        .iter()
                        .any(|supported| supported.eq_ignore_ascii_case(extension))
            })
            .map(|entry| entry.package.file_icon())
            .unwrap_or_else(|| crate::widgets::icons::file_icon(name))
    }

    pub fn suggested_save_name(&self, path: &Path) -> Option<&str> {
        let extension = path.extension()?.to_str()?;
        self.enabled_entries()
            .find(|entry| {
                entry
                    .package
                    .file_extensions()
                    .iter()
                    .any(|supported| supported.eq_ignore_ascii_case(extension))
            })
            .and_then(|entry| entry.package.suggested_save_name())
    }

    pub fn new_file(&self, id: &str, index: usize) -> Option<PackageFile> {
        self.entries
            .iter()
            .find(|entry| entry.enabled && entry.package.id() == id)
            .and_then(|entry| entry.package.new_file(index))
    }

    pub fn completions(
        &self,
        path: &Path,
        source: &str,
        prefix: &str,
        cursor_offset: usize,
    ) -> Vec<CompletionSuggestion> {
        let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
            return Vec::new();
        };
        self.enabled_entries()
            .find(|entry| {
                entry
                    .package
                    .file_extensions()
                    .iter()
                    .any(|supported| supported.eq_ignore_ascii_case(extension))
            })
            .map(|entry| entry.package.completions(source, prefix, cursor_offset))
            .unwrap_or_default()
    }

    pub fn diagnostics_for_path(&self, path: &Path, source: &str) -> Vec<Diagnostic> {
        let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
            return Vec::new();
        };
        self.enabled_entries()
            .find(|entry| {
                entry
                    .package
                    .file_extensions()
                    .iter()
                    .any(|supported| supported.eq_ignore_ascii_case(extension))
            })
            .map(|entry| {
                entry
                    .package
                    .diagnostics(source, &path.display().to_string())
            })
            .unwrap_or_default()
    }

    pub fn flowgraphs_for_path(&self, path: &Path, source: &str) -> Vec<MethodFlow> {
        let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
            return Vec::new();
        };
        self.enabled_entries()
            .find(|entry| {
                entry
                    .package
                    .file_extensions()
                    .iter()
                    .any(|supported| supported.eq_ignore_ascii_case(extension))
            })
            .map(|entry| {
                entry
                    .package
                    .flowgraphs(source, &path.display().to_string())
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::PackageRegistry;
    use std::path::Path;

    #[test]
    fn disabling_java_falls_back_to_plain_text_settings() {
        let mut registry = PackageRegistry::with_java();
        let java_path = Path::new("Main.java");

        assert_eq!(registry.settings_for_path(java_path).token, "java");
        assert!(registry.set_enabled("java", false));
        assert_eq!(registry.settings_for_path(java_path).token, "txt");
        assert!(!registry.supports_path(java_path));
        assert_eq!(registry.enabled_entries().count(), 0);
        assert_eq!(
            registry.file_icon("Main.java"),
            crate::widgets::icons::Icon::File
        );
    }

    #[test]
    fn enabled_java_owns_its_file_icon() {
        let registry = PackageRegistry::with_java();

        assert_eq!(
            registry.file_icon("Main.java"),
            crate::widgets::icons::Icon::FileCode
        );
    }

    #[test]
    fn java_new_file_template_is_owned_by_the_package_and_disabled_with_it() {
        let mut registry = PackageRegistry::with_java();
        let new_file = registry.new_file("java", 1).unwrap();
        assert_eq!(new_file.name, "Untitled-1.java");
        assert!(new_file.contents.starts_with("public class Untitled1"));
        assert!(
            new_file
                .contents
                .contains("System.out.println(\"Hello World\");")
        );
        assert_eq!(
            registry.suggested_save_name(Path::new("Untitled-1.java")),
            Some("Untitled.java")
        );

        assert!(registry.set_enabled("java", false));
        assert!(registry.new_file("java", 2).is_none());
        assert_eq!(
            registry.suggested_save_name(Path::new("Untitled-1.java")),
            None
        );
    }
}
