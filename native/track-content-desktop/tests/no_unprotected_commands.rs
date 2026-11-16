use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use syn::visit::Visit;
use syn::{Expr, ExprCall, ExprMethodCall, ExprPath, ItemType, ItemUse, Type, UseTree};

const ALLOWLIST_EXPLICIT_GUI: &[&str] = &["explorer.exe", "notepad.exe", "open", "xdg-open"];

#[test]
fn all_process_commands_must_use_background_or_explicit_gui_creation() {
    let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    collect_rust_files(&src_dir, &mut files).expect("enumerate Rust source files");

    let mut violations = Vec::new();
    for path in files {
        if path == src_dir.join("system_command.rs") {
            continue;
        }

        let content = fs::read_to_string(&path).expect("read Rust source");
        violations.extend(
            source_violations(&content)
                .into_iter()
                .map(|message| format!("{}: {message}", path.display())),
        );
    }

    assert!(
        violations.is_empty(),
        "Unprotected process creation found. Use system_command::background_command (or its flags variant); direct process creation is reserved for the explicit GUI allowlist:\n{}",
        violations.join("\n")
    );
}

#[test]
fn scanner_rejects_unlisted_and_aliased_command_constructors() {
    let source = r#"
        use std::process::Command as DirectCommand;
        use std::process as process_alias;
        use process_alias::Command as ModuleAliasCommand;
        fn launch(program: &str) {
            let _ = DirectCommand::new(program);
            let _ = ModuleAliasCommand::new(program);
            let _ = std::process::Command::new("ffmpeg");
        }
    "#;

    let violations = source_violations(source);
    assert_eq!(violations.len(), 3, "{violations:?}");
}

#[test]
fn scanner_rejects_ufcs_function_pointers_and_macro_constructors() {
    let source = r#"
        fn launch() {
            let _factory = std::process::Command::new;
            let _ = <std::process::Command>::new("ffmpeg");
        }
        macro_rules! unprotected {
            () => {
                std::process::Command::new("ffmpeg");
                command.creation_flags(0x0800_0000);
            };
        }
    "#;

    let violations = source_violations(source);
    assert_eq!(violations.len(), 4, "{violations:?}");
}

#[test]
fn scanner_rejects_ufcs_command_constructors_and_flags_inside_macros() {
    let source = r#"
        macro_rules! unprotected {
            () => {
                <std::process::Command>::new("ffmpeg");
                <std::process::Command as std::os::windows::process::CommandExt>::creation_flags(
                    &mut command,
                    0,
                );
            };
        }
    "#;

    let violations = source_violations(source);
    assert_eq!(violations.len(), 2, "{violations:?}");
}

#[test]
fn scanner_rejects_constructor_macros_using_type_metavariables() {
    let source = r#"
        macro_rules! launch {
            ($command_ty:ty, $program:expr) => { <$command_ty>::new($program) };
        }
    "#;

    let violations = source_violations(source);
    assert_eq!(violations.len(), 1, "{violations:?}");
}

#[test]
fn scanner_allows_only_explicit_gui_executables() {
    let source = r#"
        fn open_user_folder() {
            let _ = std::process::Command::new("explorer.exe");
            let _ = std::process::Command::new("ffmpeg");
        }
    "#;

    let violations = source_violations(source);
    assert_eq!(violations.len(), 1, "{violations:?}");
}

#[test]
fn scanner_rejects_manual_windows_creation_flags() {
    let source = r#"
        fn launch(mut command: std::process::Command) {
            command.creation_flags(0x0800_0000);
            std::os::windows::process::CommandExt::creation_flags(&mut command, 0);
            <std::process::Command as std::os::windows::process::CommandExt>::creation_flags(
                &mut command,
                0,
            );
        }
    "#;

    let violations = source_violations(source);
    assert_eq!(violations.len(), 3, "{violations:?}");
    assert!(violations[0].contains("creation_flags"));
}

fn collect_rust_files(directory: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_rust_files(&path, files)?;
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    Ok(())
}

fn source_violations(source: &str) -> Vec<String> {
    let syntax = syn::parse_file(source).expect("parse Rust source");
    let mut process_modules = HashSet::from(["process".to_owned()]);
    let mut module_imports = ProcessModuleAliasCollector {
        aliases: &mut process_modules,
    };
    module_imports.visit_file(&syntax);

    let mut aliases = HashSet::from(["Command".to_owned()]);
    let mut imports = CommandAliasCollector {
        aliases: &mut aliases,
        process_modules: &process_modules,
    };
    imports.visit_file(&syntax);

    let mut visitor = ProcessCommandVisitor {
        command_names: aliases,
        violations: Vec::new(),
    };
    visitor.visit_file(&syntax);
    visitor.violations
}

struct CommandAliasCollector<'a> {
    aliases: &'a mut HashSet<String>,
    process_modules: &'a HashSet<String>,
}

impl<'ast> Visit<'ast> for CommandAliasCollector<'_> {
    fn visit_item_use(&mut self, item: &'ast ItemUse) {
        collect_imported_command_aliases(
            &item.tree,
            &mut Vec::new(),
            self.process_modules,
            self.aliases,
        );
        syn::visit::visit_item_use(self, item);
    }

    fn visit_item_type(&mut self, item: &'ast ItemType) {
        if let Type::Path(path) = item.ty.as_ref() {
            if path
                .path
                .segments
                .last()
                .is_some_and(|segment| segment.ident == "Command")
            {
                self.aliases.insert(item.ident.to_string());
            }
        }
        syn::visit::visit_item_type(self, item);
    }
}

fn collect_imported_command_aliases(
    tree: &UseTree,
    prefix: &mut Vec<String>,
    process_modules: &HashSet<String>,
    aliases: &mut HashSet<String>,
) {
    match tree {
        UseTree::Path(path) => {
            prefix.push(path.ident.to_string());
            collect_imported_command_aliases(&path.tree, prefix, process_modules, aliases);
            prefix.pop();
        }
        UseTree::Name(name) => {
            if name.ident == "Command" && is_process_path(prefix, process_modules) {
                aliases.insert("Command".to_owned());
            }
        }
        UseTree::Rename(rename) => {
            if rename.ident == "Command" && is_process_path(prefix, process_modules) {
                aliases.insert(rename.rename.to_string());
            }
        }
        UseTree::Group(group) => {
            for item in &group.items {
                collect_imported_command_aliases(item, prefix, process_modules, aliases);
            }
        }
        UseTree::Glob(_) => {}
    }
}

fn is_process_path(prefix: &[String], process_modules: &HashSet<String>) -> bool {
    prefix.ends_with(&["std".to_owned(), "process".to_owned()])
        || prefix
            .last()
            .is_some_and(|module| process_modules.contains(module))
}

struct ProcessModuleAliasCollector<'a> {
    aliases: &'a mut HashSet<String>,
}

impl<'ast> Visit<'ast> for ProcessModuleAliasCollector<'_> {
    fn visit_item_use(&mut self, item: &'ast ItemUse) {
        collect_imported_process_module_aliases(&item.tree, &mut Vec::new(), self.aliases);
        syn::visit::visit_item_use(self, item);
    }
}

fn collect_imported_process_module_aliases(
    tree: &UseTree,
    prefix: &mut Vec<String>,
    aliases: &mut HashSet<String>,
) {
    match tree {
        UseTree::Path(path) => {
            prefix.push(path.ident.to_string());
            collect_imported_process_module_aliases(&path.tree, prefix, aliases);
            prefix.pop();
        }
        UseTree::Name(name) => {
            if name.ident == "process" && prefix.ends_with(&["std".to_owned()]) {
                aliases.insert("process".to_owned());
            }
        }
        UseTree::Rename(rename) => {
            if rename.ident == "process" && prefix.ends_with(&["std".to_owned()]) {
                aliases.insert(rename.rename.to_string());
            }
        }
        UseTree::Group(group) => {
            for item in &group.items {
                collect_imported_process_module_aliases(item, prefix, aliases);
            }
        }
        UseTree::Glob(_) => {}
    }
}

struct ProcessCommandVisitor {
    command_names: HashSet<String>,
    violations: Vec<String>,
}

impl ProcessCommandVisitor {
    fn is_command_constructor(&self, expression: &Expr) -> bool {
        let Expr::Path(path) = expression else {
            return false;
        };
        self.is_command_constructor_path(path)
    }

    fn is_command_constructor_path(&self, path: &ExprPath) -> bool {
        let segments: Vec<_> = path.path.segments.iter().collect();
        if !segments
            .last()
            .is_some_and(|segment| segment.ident == "new")
        {
            return false;
        }
        if segments.len() >= 2
            && segments
                .get(segments.len() - 2)
                .is_some_and(|segment| self.command_names.contains(&segment.ident.to_string()))
        {
            return true;
        }
        path.qself.as_ref().is_some_and(|qualified| {
            matches!(
                qualified.ty.as_ref(),
                Type::Path(owner)
                    if owner.path.segments.last().is_some_and(|segment| {
                        self.command_names.contains(&segment.ident.to_string())
                    })
            )
        })
    }

    fn allowed_gui_call(&self, call: &ExprCall) -> bool {
        if !self.is_command_constructor(call.func.as_ref()) {
            return false;
        }
        matches!(
            call.args.first(),
            Some(Expr::Lit(literal))
                if matches!(&literal.lit, syn::Lit::Str(program) if ALLOWLIST_EXPLICIT_GUI.contains(&program.value().as_str()))
        )
    }

    fn is_creation_flags_path(&self, expression: &Expr) -> bool {
        matches!(
            expression,
            Expr::Path(path)
                if path.path.segments.last().is_some_and(|segment| segment.ident == "creation_flags")
        )
    }
}

impl<'ast> Visit<'ast> for ProcessCommandVisitor {
    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        if self.is_creation_flags_path(call.func.as_ref()) {
            self.violations
                .push("UFCS creation_flags call bypasses system_command".to_owned());
            for argument in &call.args {
                self.visit_expr(argument);
            }
        } else if self.is_command_constructor(call.func.as_ref()) {
            if !self.allowed_gui_call(call) {
                self.violations.push(
                    "direct Command::new call is not an allowlisted GUI executable".to_owned(),
                );
            }
            for argument in &call.args {
                self.visit_expr(argument);
            }
        } else {
            syn::visit::visit_expr_call(self, call);
        }
    }

    fn visit_expr_path(&mut self, path: &'ast ExprPath) {
        if self.is_creation_flags_path(&Expr::Path(path.clone())) {
            self.violations
                .push("UFCS creation_flags reference bypasses system_command".to_owned());
        } else if self.is_command_constructor_path(path) {
            self.violations
                .push("direct reference to Command::new bypasses system_command".to_owned());
        } else {
            syn::visit::visit_expr_path(self, path);
        }
    }

    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        if call.method == "creation_flags" {
            self.violations
                .push("manual creation_flags call bypasses system_command".to_owned());
        }
        syn::visit::visit_expr_method_call(self, call);
    }

    fn visit_macro(&mut self, macro_call: &'ast syn::Macro) {
        let tokens = macro_call.tokens.to_string();
        let compact_tokens: String = tokens
            .chars()
            .filter(|character| !character.is_whitespace())
            .collect();
        if self.command_names.iter().any(|name| {
            compact_tokens.contains(&format!("{name}::new"))
                || compact_tokens.contains(&format!("{name}>::new"))
        }) {
            self.violations
                .push("Command::new inside a macro bypasses system_command".to_owned());
        }
        if compact_tokens.contains(".creation_flags") || compact_tokens.contains("::creation_flags")
        {
            self.violations.push(
                "manual creation_flags call inside a macro bypasses system_command".to_owned(),
            );
        }
        if macro_has_metavariable_new_call(&compact_tokens) {
            self.violations.push(
                "macro builds a ::new constructor from a metavariable; route process construction through system_command"
                    .to_owned(),
            );
        }
        syn::visit::visit_macro(self, macro_call);
    }
}

fn macro_has_metavariable_new_call(tokens: &str) -> bool {
    let mut remainder = tokens;
    while let Some(marker) = remainder.find('$') {
        remainder = &remainder[marker + 1..];
        let name_length = remainder
            .chars()
            .take_while(|character| character.is_ascii_alphanumeric() || *character == '_')
            .map(char::len_utf8)
            .sum::<usize>();
        if name_length == 0 {
            continue;
        }
        let after_name = &remainder[name_length..];
        if after_name.starts_with("::new") || after_name.starts_with(">::new") {
            return true;
        }
        remainder = after_name;
    }
    false
}
