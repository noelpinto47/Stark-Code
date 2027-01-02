use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

use serde::Deserialize;

use crate::packages::{
    CompletionKind, CompletionSuggestion, MethodFlow, Package, PackageContext, PackageFile,
    PackageSetting,
};
use crate::widgets::icons::Icon;

const FILE_EXTENSIONS: &[&str] = &["java"];
const COMPILER_HELPER: &str = include_str!("Helper.java");
const JAVA_KEYWORDS: &[&str] = &[
    "abstract",
    "assert",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "final",
    "finally",
    "float",
    "for",
    "if",
    "goto",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "long",
    "native",
    "new",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "try",
    "void",
    "volatile",
    "while",
    "var",
    "record",
    "sealed",
    "permits",
    "yield",
    "true",
    "false",
    "null",
];
const JAVA_LANG_TYPES: &[&str] = &[
    "AutoCloseable",
    "Boolean",
    "Byte",
    "Character",
    "Class",
    "Comparable",
    "Double",
    "Enum",
    "Exception",
    "Float",
    "Integer",
    "Long",
    "Math",
    "Number",
    "Object",
    "Process",
    "ProcessBuilder",
    "Record",
    "Runtime",
    "RuntimeException",
    "Short",
    "String",
    "StringBuffer",
    "StringBuilder",
    "System",
    "Thread",
    "Throwable",
];
const JAVA_OBJECT_METHODS: &[&str] = &[
    "clone",
    "equals",
    "finalize",
    "getClass",
    "hashCode",
    "notify",
    "notifyAll",
    "toString",
    "wait",
];

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Diagnostic {
    pub file: String,
    pub line: i64,
    pub column: i64,
    #[serde(rename = "endLine")]
    pub end_line: i64,
    #[serde(rename = "endColumn")]
    pub end_column: i64,
    pub severity: String,
    #[serde(skip)]
    pub phase: DiagnosticPhase,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticPhase {
    Syntax,
    Compile,
    Runtime,
}

impl Default for DiagnosticPhase {
    fn default() -> Self {
        Self::Compile
    }
}

pub fn parse_diagnostics(stdout: &str) -> Result<Vec<Diagnostic>, serde_json::Error> {
    stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            serde_json::from_str(line).map(|mut diagnostic: Diagnostic| {
                diagnostic.phase = DiagnosticPhase::Compile;
                diagnostic
            })
        })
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

/// Compile `source_files` with the bundled helper and return the collected
/// diagnostics and class output. When `source_path` is set, javac resolves
/// referenced types from that directory tree (implicit compilation), so files
/// imported from elsewhere in the workspace compile together with the active
/// one without compiling unrelated broken files.
pub fn compile_sources_with_java(
    java: &str,
    source_files: &[PathBuf],
    source_path: Option<&Path>,
) -> Result<CompilationOutput, JavaPackageError> {
    let temp_dir = tempfile::tempdir()?;
    let helper_path = temp_dir.path().join("Helper.java");
    let output_dir = temp_dir.path().join("classes");
    fs::write(&helper_path, COMPILER_HELPER)?;
    fs::create_dir(&output_dir)?;

    let output = Command::new(java)
        .arg(helper_path)
        .arg(&output_dir)
        .arg(source_path.unwrap_or_else(|| Path::new("")))
        .args(source_files)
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
            active_pin: active_toolchain
                .as_ref()
                .map(|toolchain| toolchain.path.clone()),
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

    fn detected_toolchains(&self) -> Vec<String> {
        self.detected_toolchains.clone()
    }

    fn active_toolchain(&self) -> Option<String> {
        self.active_pin.clone()
    }

    fn select_toolchain(&mut self, path: &str) -> bool {
        let Some(toolchain) = resolve_toolchain(path) else {
            return false;
        };
        if !self
            .detected_toolchains
            .iter()
            .any(|candidate| candidate == path)
        {
            self.detected_toolchains.push(path.to_string());
        }
        self.active_pin = Some(toolchain.path);
        self.active_jdk_version = Some(toolchain.version);
        true
    }

    fn suggested_save_name(&self) -> Option<&str> {
        Some("Untitled.java")
    }

    fn new_file(&self, index: usize) -> Option<PackageFile> {
        let name = format!("Untitled-{index}.java");
        Some(PackageFile {
            contents: java_file_template(&name, None),
            name,
        })
    }

    fn completions(
        &self,
        source: &str,
        prefix: &str,
        cursor_offset: usize,
    ) -> Vec<CompletionSuggestion> {
        java_completions(&self.grammar, source, prefix, cursor_offset)
    }

    fn diagnostics(&self, source: &str, file: &str) -> Vec<Diagnostic> {
        java_diagnostics(&self.grammar, source, file)
    }

    fn flowgraphs(&self, source: &str, _file: &str) -> Vec<MethodFlow> {
        super::java_flow::method_flows(&self.grammar, source)
    }
}

fn java_diagnostics(grammar: &tree_sitter::Language, source: &str, file: &str) -> Vec<Diagnostic> {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(grammar)
        .expect("the bundled Java grammar must load");
    let Some(tree) = parser.parse(source, None) else {
        return Vec::new();
    };
    let root = tree.root_node();
    if root.has_error() {
        return first_syntax_error(root).map_or_else(Vec::new, |node| {
            vec![diagnostic_at(
                file,
                node,
                "ERROR",
                DiagnosticPhase::Syntax,
                "Incomplete or invalid Java syntax".to_string(),
            )]
        });
    }

    let mut type_names = JAVA_LANG_TYPES
        .iter()
        .map(|name| (*name).to_string())
        .collect::<BTreeSet<_>>();
    let mut method_names = BTreeSet::new();
    collect_symbols(root, source.as_bytes(), &mut type_names, &mut method_names);

    let mut declared_names = type_names;
    declared_names.extend(method_names.iter().cloned());
    let mut local_variables = Vec::new();
    collect_declared_variables(
        root,
        source.as_bytes(),
        &mut declared_names,
        &mut local_variables,
    );

    let mut references = Vec::new();
    collect_variable_references(root, source.as_bytes(), &mut references);
    let mut diagnostics = references
        .iter()
        .filter(|(name, _)| !declared_names.contains(name))
        .map(|(name, node)| {
            diagnostic_at(
                file,
                *node,
                "ERROR",
                DiagnosticPhase::Compile,
                format!("Variable '{name}' is not declared"),
            )
        })
        .collect::<Vec<_>>();
    let mut known_methods = method_names;
    known_methods.extend(JAVA_OBJECT_METHODS.iter().map(|name| (*name).to_string()));
    let static_import_wildcard =
        collect_static_import_methods(root, source.as_bytes(), &mut known_methods);
    if !static_import_wildcard {
        collect_undeclared_methods(
            root,
            source.as_bytes(),
            file,
            &known_methods,
            &mut diagnostics,
        );
    }
    diagnostics.extend(local_variables.into_iter().filter_map(|(name, node)| {
        (!references.iter().any(|(reference, _)| reference == &name)).then(|| {
            diagnostic_at(
                file,
                node,
                "WARNING",
                DiagnosticPhase::Compile,
                format!("Variable '{name}' is never used"),
            )
        })
    }));
    diagnostics.sort_by_key(|diagnostic| (diagnostic.line, diagnostic.column));
    diagnostics
}

fn collect_static_import_methods(
    node: tree_sitter::Node<'_>,
    source: &[u8],
    known_methods: &mut BTreeSet<String>,
) -> bool {
    let mut wildcard_import = false;
    if node.kind() == "import_declaration"
        && let Ok(declaration) = node.utf8_text(source)
        && let Some(imported) = declaration
            .trim()
            .strip_prefix("import static ")
            .map(|imported| imported.trim_end_matches(';').trim())
    {
        if imported.ends_with(".*") {
            wildcard_import = true;
        } else if let Some(name) = imported.split('.').next_back() {
            known_methods.insert(name.to_string());
        }
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        wildcard_import |= collect_static_import_methods(child, source, known_methods);
    }
    wildcard_import
}

fn collect_undeclared_methods(
    node: tree_sitter::Node<'_>,
    source: &[u8],
    file: &str,
    known_methods: &BTreeSet<String>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let has_local_receiver = node
        .child_by_field_name("object")
        .is_none_or(|object| object.utf8_text(source).is_ok_and(|text| text == "this"));
    if node.kind() == "method_invocation"
        && has_local_receiver
        && let Some(name) = node.child_by_field_name("name")
        && let Ok(name_text) = name.utf8_text(source)
        && !known_methods.contains(name_text)
    {
        diagnostics.push(diagnostic_at(
            file,
            name,
            "ERROR",
            DiagnosticPhase::Compile,
            format!("Method '{name_text}' is not declared"),
        ));
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_undeclared_methods(child, source, file, known_methods, diagnostics);
    }
}

fn first_syntax_error(node: tree_sitter::Node<'_>) -> Option<tree_sitter::Node<'_>> {
    if node.is_error() || node.is_missing() {
        return Some(node);
    }

    let mut cursor = node.walk();
    node.children(&mut cursor).find_map(first_syntax_error)
}

fn collect_declared_variables<'tree>(
    node: tree_sitter::Node<'tree>,
    source: &[u8],
    declared_names: &mut BTreeSet<String>,
    local_variables: &mut Vec<(String, tree_sitter::Node<'tree>)>,
) {
    if matches!(
        node.kind(),
        "local_variable_declaration" | "field_declaration"
    ) {
        let is_local = node.kind() == "local_variable_declaration";
        let mut cursor = node.walk();
        for declarator in node
            .children(&mut cursor)
            .filter(|child| child.kind() == "variable_declarator")
        {
            if let Some(name) = declarator.child_by_field_name("name")
                && let Ok(text) = name.utf8_text(source)
            {
                declared_names.insert(text.to_string());
                if is_local {
                    local_variables.push((text.to_string(), name));
                }
            }
        }
    }

    if matches!(
        node.kind(),
        "formal_parameter"
            | "catch_formal_parameter"
            | "enhanced_for_statement"
            | "resource"
            | "receiver_parameter"
            | "enum_constant"
    ) && let Some(name) = node.child_by_field_name("name")
        && let Ok(text) = name.utf8_text(source)
    {
        declared_names.insert(text.to_string());
    }
    if node.kind() == "lambda_expression"
        && let Some(parameters) = node.child_by_field_name("parameters")
    {
        if parameters.kind() == "identifier"
            && let Ok(name) = parameters.utf8_text(source)
        {
            declared_names.insert(name.to_string());
        }
        let mut cursor = parameters.walk();
        for parameter in parameters
            .children(&mut cursor)
            .filter(|child| child.kind() == "identifier")
        {
            if let Ok(name) = parameter.utf8_text(source) {
                declared_names.insert(name.to_string());
            }
        }
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_declared_variables(child, source, declared_names, local_variables);
    }
}

fn collect_variable_references<'tree>(
    node: tree_sitter::Node<'tree>,
    source: &[u8],
    references: &mut Vec<(String, tree_sitter::Node<'tree>)>,
) {
    if node.kind() == "identifier"
        && is_variable_reference(node)
        && let Ok(name) = node.utf8_text(source)
    {
        references.push((name.to_string(), node));
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_variable_references(child, source, references);
    }
}

fn is_variable_reference(node: tree_sitter::Node<'_>) -> bool {
    let mut current = node;
    loop {
        if matches!(
            current.kind(),
            "import_declaration" | "package_declaration" | "module_declaration"
        ) {
            return false;
        }
        let Some(parent) = current.parent() else {
            return true;
        };
        if ["name", "field", "label", "package"]
            .iter()
            .filter_map(|field| parent.child_by_field_name(field))
            .any(|field| field.start_byte() == current.start_byte())
        {
            return false;
        }
        current = parent;
    }
}

fn diagnostic_at(
    file: &str,
    node: tree_sitter::Node<'_>,
    severity: &str,
    phase: DiagnosticPhase,
    message: String,
) -> Diagnostic {
    let position = node.start_position();
    let end_position = node.end_position();
    Diagnostic {
        file: file.to_string(),
        line: position.row as i64 + 1,
        column: position.column as i64 + 1,
        end_line: end_position.row as i64 + 1,
        end_column: end_position.column as i64 + 1,
        severity: severity.to_string(),
        phase,
        message,
    }
}

fn java_completions(
    grammar: &tree_sitter::Language,
    source: &str,
    prefix: &str,
    cursor_offset: usize,
) -> Vec<CompletionSuggestion> {
    if prefix.is_empty() || cursor_offset > source.len() {
        return Vec::new();
    }

    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(grammar)
        .expect("the bundled Java grammar must load");
    let Some(tree) = parser.parse(source, None) else {
        return Vec::new();
    };
    if inside_non_code(&tree, cursor_offset) {
        return Vec::new();
    }

    let mut type_names = JAVA_LANG_TYPES
        .iter()
        .map(|name| (*name).to_string())
        .collect::<BTreeSet<_>>();
    let mut methods = BTreeSet::new();
    collect_symbols(
        tree.root_node(),
        source.as_bytes(),
        &mut type_names,
        &mut methods,
    );
    let mut suggestions = type_names
        .into_iter()
        .filter(|name| name.starts_with(prefix) && name != prefix)
        .map(|name| CompletionSuggestion {
            label: name.clone(),
            insert_text: name,
            kind: CompletionKind::Type,
        })
        .collect::<Vec<_>>();
    suggestions.extend(
        methods
            .into_iter()
            .filter(|name| name.starts_with(prefix) && name != prefix)
            .map(|name| CompletionSuggestion {
                label: format!("{name}()"),
                insert_text: format!("{name}()"),
                kind: CompletionKind::Method,
            }),
    );
    suggestions.extend(
        JAVA_KEYWORDS
            .iter()
            .filter(|keyword| keyword.starts_with(prefix) && **keyword != prefix)
            .map(|keyword| CompletionSuggestion {
                label: (*keyword).to_string(),
                insert_text: (*keyword).to_string(),
                kind: CompletionKind::Keyword,
            }),
    );
    suggestions
}

fn inside_non_code(tree: &tree_sitter::Tree, cursor_offset: usize) -> bool {
    let offset = cursor_offset.min(tree.root_node().end_byte());
    let start = offset.saturating_sub(1);
    let Some(mut node) = tree.root_node().descendant_for_byte_range(start, offset) else {
        return false;
    };
    loop {
        if matches!(
            node.kind(),
            "line_comment" | "block_comment" | "string_literal" | "character_literal"
        ) {
            return true;
        }
        let Some(parent) = node.parent() else {
            return false;
        };
        node = parent;
    }
}

fn collect_symbols(
    node: tree_sitter::Node<'_>,
    source: &[u8],
    type_names: &mut BTreeSet<String>,
    method_names: &mut BTreeSet<String>,
) {
    if node.kind() == "method_declaration"
        && let Some(name) = node.child_by_field_name("name")
        && let Ok(name) = name.utf8_text(source)
    {
        method_names.insert(name.to_string());
    }
    if node.kind() == "type_identifier"
        && let Ok(name) = node.utf8_text(source)
    {
        type_names.insert(name.to_string());
    }
    if node.kind() == "import_declaration"
        && let Ok(declaration) = node.utf8_text(source)
        && !declaration.trim_start().starts_with("import static ")
        && let Some(name) = declaration
            .trim()
            .trim_start_matches("import ")
            .trim_end_matches(';')
            .split('.')
            .next_back()
        && name != "*"
    {
        type_names.insert(name.to_string());
    }
    if matches!(
        node.kind(),
        "class_declaration"
            | "interface_declaration"
            | "enum_declaration"
            | "record_declaration"
            | "annotation_type_declaration"
    ) && let Some(name) = node.child_by_field_name("name")
        && let Ok(name) = name.utf8_text(source)
    {
        type_names.insert(name.to_string());
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_symbols(child, source, type_names, method_names);
    }
}

fn detect_toolchains() -> Vec<String> {
    let executable = if cfg!(windows) { "java.exe" } else { "java" };
    let mut candidates = Vec::<PathBuf>::new();
    if let Some(java_home) = env::var_os("JAVA_HOME") {
        candidates.push(PathBuf::from(java_home).join("bin").join(executable));
    }
    if let Some(path) = env::var_os("PATH") {
        candidates.extend(env::split_paths(&path).map(|directory| directory.join(executable)));
    }

    for home in common_jdk_homes() {
        candidates.push(home.join("bin").join(executable));
    }

    let mut detected = Vec::new();
    for candidate in candidates {
        let display = candidate.to_string_lossy().into_owned();
        if candidate.is_file()
            && resolve_toolchain(&display).is_some()
            && !detected.contains(&display)
        {
            detected.push(display);
        }
    }
    detected
}

fn common_jdk_homes() -> Vec<PathBuf> {
    let mut homes = Vec::new();
    #[cfg(target_os = "macos")]
    {
        for root in [
            PathBuf::from("/Library/Java/JavaVirtualMachines"),
            PathBuf::from("/System/Library/Java/JavaVirtualMachines"),
        ] {
            if let Ok(entries) = fs::read_dir(root) {
                for entry in entries.flatten() {
                    let home = entry.path();
                    homes.push(home.join("Contents").join("Home"));
                }
            }
        }
        for root in [
            PathBuf::from("/opt/homebrew/opt"),
            PathBuf::from("/usr/local/opt"),
        ] {
            if let Ok(entries) = fs::read_dir(root) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if name == "openjdk" || name.starts_with("openjdk@") {
                        homes.push(entry.path());
                    }
                }
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        for root in [PathBuf::from("/usr/lib/jvm"), PathBuf::from("/usr/java")] {
            if let Ok(entries) = fs::read_dir(root) {
                homes.extend(entries.flatten().map(|entry| entry.path()));
            }
        }
    }
    #[cfg(target_os = "windows")]
    if let Some(program_files) = env::var_os("ProgramFiles") {
        let root = PathBuf::from(program_files).join("Java");
        if let Ok(entries) = fs::read_dir(root) {
            homes.extend(entries.flatten().map(|entry| entry.path()));
        }
    }
    homes
}

pub fn java_file_template(file_name: &str, parent_folder: Option<&Path>) -> String {
    let class_name = pascal_case(
        Path::new(file_name)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("Main"),
    );
    let package_name = parent_folder
        .and_then(Path::file_name)
        .and_then(|name| name.to_str())
        .map(java_identifier);
    let package_line = package_name
        .map(|name| format!("package {name};\n\n"))
        .unwrap_or_default();

    format!(
        "{package_line}public class {class_name} {{\n\n    public static void main(String[] args) {{\n        System.out.println(\"Hello World\");\n    }}\n}}\n"
    )
}

fn pascal_case(value: &str) -> String {
    let mut result = String::new();
    let mut capitalize = true;
    for character in value.chars() {
        if !character.is_ascii_alphanumeric() && character != '_' && character != '$' {
            capitalize = true;
            continue;
        }
        if character == '_' || character == '$' {
            capitalize = true;
        } else if capitalize {
            result.extend(character.to_uppercase());
            capitalize = false;
        } else {
            result.push(character);
        }
    }
    if result.is_empty() || result.as_bytes()[0].is_ascii_digit() {
        result.insert_str(0, "Main");
    }
    result
}

fn java_identifier(value: &str) -> String {
    let mut result = String::new();
    for (index, character) in value.chars().enumerate() {
        if character.is_ascii_alphanumeric() || character == '_' || character == '$' {
            if index == 0 && character.is_ascii_digit() {
                result.push('_');
            }
            result.push(character);
        } else {
            result.push('_');
        }
    }
    if result.is_empty() {
        "workspace".to_string()
    } else {
        if JAVA_KEYWORDS.contains(&result.as_str()) {
            result.push('_');
        }
        result
    }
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

    resolved
        .into_iter()
        .max_by(|left, right| left.version_order.cmp(&right.version_order))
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
    use super::{JavaPackage, java_file_template, parse_javac_version};
    use crate::packages::{CompletionKind, DiagnosticPhase, Package};
    use std::fs;
    use std::path::Path;

    #[test]
    fn parses_javac_stdout_version() {
        assert_eq!(
            parse_javac_version("javac 21.0.5\n"),
            Some(("21.0.5".to_string(), vec![21, 0, 5]))
        );
    }

    #[test]
    fn java_template_uses_parent_package_and_pascal_case_filename() {
        let contents =
            java_file_template("climbing_stairs.java", Some(Path::new("CommonProblems")));

        assert!(contents.starts_with("package CommonProblems;\n\npublic class ClimbingStairs"));
        assert!(contents.contains("public static void main(String[] args)"));
        assert!(contents.contains("System.out.println(\"Hello World\");"));
    }

    #[test]
    fn default_active_pin_is_a_discovered_toolchain_with_a_version() {
        let package = JavaPackage::default();
        if package.detected_toolchains.is_empty() {
            return;
        }
        let active_pin = package
            .active_pin
            .as_ref()
            .expect("a discovered JDK is active");
        assert!(package.detected_toolchains.contains(active_pin));
        assert!(package.active_jdk_version().is_some());
    }

    #[test]
    fn selecting_a_detected_toolchain_updates_the_active_compiler() {
        let mut package = JavaPackage::default();
        let Some(path) = package.detected_toolchains.first().cloned() else {
            return;
        };

        assert!(package.select_toolchain(&path));
        assert_eq!(
            package.compiler_executable().as_deref(),
            Some(path.as_str())
        );
        assert!(package.active_jdk_version().is_some());
        assert!(!package.select_toolchain("/definitely/not/a/jdk/bin/java"));
    }

    #[test]
    fn completions_include_matching_keywords_and_methods_from_the_file() {
        let package = JavaPackage::default();
        let source = "class Main { void calculateValue() {} void test() { cal } }";
        let offset = source.find("cal }").expect("find incomplete call") + 3;
        let suggestions = package.completions(source, "cal", offset);

        assert!(suggestions.iter().any(|suggestion| {
            suggestion.kind == CompletionKind::Method
                && suggestion.label == "calculateValue()"
                && suggestion.insert_text == "calculateValue()"
        }));

        let keyword_source = "class Main { void test() { pu } }";
        let keyword_offset = keyword_source.find("pu }").expect("find partial keyword") + 2;
        let suggestions = package.completions(keyword_source, "pu", keyword_offset);
        assert!(suggestions.iter().any(|suggestion| {
            suggestion.kind == CompletionKind::Keyword && suggestion.label == "public"
        }));
    }

    #[test]
    fn completions_include_standard_and_imported_java_types() {
        let package = JavaPackage::default();
        let source = "import java.util.HashSet; class Main { String value; void test() { Strin } }";
        let offset = source.find("Strin }").expect("find partial String") + 5;
        let suggestions = package.completions(source, "Strin", offset);
        assert!(suggestions.iter().any(|suggestion| {
            suggestion.kind == CompletionKind::Type && suggestion.label == "String"
        }));

        let import_offset = source.find("HashSet").expect("find imported type") + 4;
        let suggestions = package.completions(source, "Hash", import_offset);
        assert!(suggestions.iter().any(|suggestion| {
            suggestion.kind == CompletionKind::Type && suggestion.label == "HashSet"
        }));
    }

    #[test]
    fn live_diagnostics_report_unused_and_undeclared_variables() {
        let package = JavaPackage::default();
        let source = "class Main {\n    void run() {\n        int unused = 1;\n        int used = 2;\n        System.out.println(used);\n        System.out.println(missing);\n    }\n}\n";
        let diagnostics = package.diagnostics(source, "Main.java");

        assert_eq!(diagnostics.len(), 2);
        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.severity == "WARNING"
                && diagnostic.message == "Variable 'unused' is never used"
                && diagnostic.line == 3
        }));
        assert!(
            diagnostics.iter().any(|diagnostic| {
                diagnostic.severity == "ERROR"
                    && diagnostic.message == "Variable 'missing' is not declared"
                    && diagnostic.line == 6
            }),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn live_diagnostics_report_incomplete_java_syntax() {
        let package = JavaPackage::default();
        let diagnostics = package.diagnostics("class Main {", "Main.java");

        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, "ERROR");
        assert_eq!(diagnostics[0].phase, DiagnosticPhase::Syntax);
        assert_eq!(diagnostics[0].message, "Incomplete or invalid Java syntax");
    }

    #[test]
    fn live_diagnostics_report_undeclared_unqualified_methods() {
        let package = JavaPackage::default();
        let source = "class Main { void run() { helper(); missingMethod(); this.alsoMissing(); toString(); } void helper() {} }";
        let diagnostics = package.diagnostics(source, "Main.java");

        assert_eq!(diagnostics.len(), 2);
        assert!(
            diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity == "ERROR")
        );
        assert!(
            diagnostics.iter().any(|diagnostic| {
                diagnostic.message == "Method 'missingMethod' is not declared"
            })
        );
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| { diagnostic.message == "Method 'alsoMissing' is not declared" })
        );
    }

    #[test]
    fn completions_are_suppressed_inside_comments_and_strings() {
        let package = JavaPackage::default();
        let source = "class Main { void test() { // pub\n String value = \"pu\"; } }";
        let comment_offset = source.find("pub").expect("find comment token") + 3;
        let string_offset = source.find("\"pu\"").expect("find string") + 3;

        assert!(
            package
                .completions(source, "pub", comment_offset)
                .is_empty()
        );
        assert!(package.completions(source, "pu", string_offset).is_empty());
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

        let output = super::compile_sources_with_java(java, &[source], None)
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

        let output = super::compile_sources_with_java(java, &[source], None)
            .expect("invoke bundled compiler helper");
        let diagnostics = output.stdout.lines().collect::<Vec<_>>();

        assert_eq!(diagnostics.len(), 1, "{}", output.stdout);
        assert!(diagnostics[0].contains("\"file\":\""));
        assert!(diagnostics[0].contains("Broken.java"));
        assert!(diagnostics[0].contains("\"line\":1"));
        assert!(diagnostics[0].contains("\"severity\":\"ERROR\""));
        assert!(!output.output_dir.join("Broken.class").exists());
    }

    #[test]
    fn source_path_compiles_referenced_workspace_sources() {
        let package = JavaPackage::default();
        let Some(java) = package.active_pin.as_deref() else {
            return;
        };
        let root = tempfile::tempdir().expect("create workspace");
        let lib_dir = root.path().join("lib");
        fs::create_dir(&lib_dir).expect("create lib directory");
        fs::write(
            lib_dir.join("Echo.java"),
            "package lib;\n\npublic class Echo {\n    public static String say() { return \"hi\"; }\n}\n",
        )
        .expect("write library source");
        let main = root.path().join("Main.java");
        fs::write(
            &main,
            "import lib.Echo;\n\npublic class Main {\n    public static void main(String[] args) { System.out.println(Echo.say()); }\n}\n",
        )
        .expect("write main source");

        let without_source_path =
            super::compile_sources_with_java(java, std::slice::from_ref(&main), None)
                .expect("invoke bundled compiler helper");
        let without_source_path_diagnostics =
            super::parse_diagnostics(&without_source_path.stdout).expect("valid diagnostics");
        assert!(
            without_source_path_diagnostics
                .iter()
                .any(|diagnostic| diagnostic.severity == "ERROR"
                    && diagnostic.file.ends_with("Main.java")),
            "Main.java should not compile without a source path: {}",
            without_source_path.stdout
        );
        assert!(!without_source_path.output_dir.join("Main.class").exists());

        let with_source_path =
            super::compile_sources_with_java(java, std::slice::from_ref(&main), Some(root.path()))
                .expect("invoke bundled compiler helper");
        assert!(
            with_source_path.status.success(),
            "{}",
            with_source_path.stdout
        );
        assert!(with_source_path.output_dir.join("Main.class").is_file());
        assert!(
            with_source_path
                .output_dir
                .join("lib")
                .join("Echo.class")
                .is_file()
        );
    }

    #[cfg(unix)]
    #[test]
    fn helper_json_escapes_file_paths_with_special_characters() {
        let package = JavaPackage::default();
        let Some(java) = package.active_pin.as_deref() else {
            return;
        };
        let root = tempfile::tempdir().expect("create workspace");
        let odd_dir = root.path().join("weird\\dir\"name");
        fs::create_dir(&odd_dir).expect("create odd directory");
        let broken = odd_dir.join("Broken.java");
        fs::write(&broken, "class Broken { void x( }\n").expect("write broken source");

        let output = super::compile_sources_with_java(java, std::slice::from_ref(&broken), None)
            .expect("invoke bundled compiler helper");
        let diagnostics =
            super::parse_diagnostics(&output.stdout).expect("diagnostics stay valid JSON");

        assert!(!diagnostics.is_empty(), "{}", output.stdout);
        assert_eq!(std::path::Path::new(&diagnostics[0].file), broken.as_path());
        assert_eq!(diagnostics[0].severity, "ERROR");
    }
}
