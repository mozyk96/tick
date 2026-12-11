mod backend;
mod diagnostic;
mod ir;
mod modules;
mod optimize;
mod range;
mod semantic;
mod syntax;
pub mod tkc;

use std::path::Path;

pub use backend::{Backend, validate_target};
pub use diagnostic::Diag;

#[derive(Debug)]
pub enum CompileError {
    Diagnostic(Diag),
    Backend(String),
}

fn analyze(source: &str) -> Result<ir::Program, Diag> {
    let ast = syntax::parse(source)?;
    if let Some((_, span)) = ast.imports.first() {
        return Err(Diag::new(
            "E_MODULE_PATH",
            span.clone(),
            "local imports need a source path",
        ));
    }
    analyze_program(ast)
}

fn analyze_program(ast: syntax::Program) -> Result<ir::Program, Diag> {
    let ir = semantic::lower(ast)?;
    range::verify(&ir)?;
    Ok(ir)
}

pub fn check(source: &str) -> Result<(), Diag> {
    analyze(source).map(|_| ())
}

pub fn compile(source: &str, output: &Path, cpu: &str, release: bool) -> Result<(), CompileError> {
    let ir = analyze(source).map_err(CompileError::Diagnostic)?;
    emit(ir, output, cpu, release, Backend::Native).map_err(CompileError::Backend)
}

pub fn check_source_at(entry: &Path, source: &str) -> Result<(), String> {
    analyze_at(entry, source).map(|_| ())
}

pub fn compile_source_at(
    entry: &Path,
    source: &str,
    output: &Path,
    cpu: &str,
    release: bool,
) -> Result<(), String> {
    compile_source_at_with_backend(entry, source, output, cpu, release, Backend::Native)
}
pub fn compile_source_at_with_backend(
    entry: &Path,
    source: &str,
    output: &Path,
    cpu: &str,
    release: bool,
    backend: Backend,
) -> Result<(), String> {
    let ir = analyze_at(entry, source)?;
    emit(ir, output, cpu, release, backend)
        .map_err(|message| format!("{}: error: {message}", entry.display()))
}

fn analyze_at(entry: &Path, source: &str) -> Result<ir::Program, String> {
    let loaded = modules::load(entry, source).map_err(|e| e.to_string())?;
    analyze_program(loaded.program).map_err(|e| loaded.sources.render(&e))
}

fn emit(
    mut ir: ir::Program,
    output: &Path,
    cpu: &str,
    release: bool,
    backend: Backend,
) -> Result<(), String> {
    if release {
        optimize::run(&mut ir);
    }
    backend::emit(&ir, output, cpu, release, backend)
}
