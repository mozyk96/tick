mod backend;
mod diagnostic;
mod ir;
mod modules;
mod optimize;
mod range;
mod semantic;
mod syntax;
mod technology;
pub mod tkc;

use std::path::Path;

pub use backend::{Backend, DEFAULT_TARGET, executable_name, validate_execution, validate_target};
pub use diagnostic::Diag;
pub use technology::{PASSES, Technologies, Technology};

#[derive(Clone, Copy)]
pub struct BuildOptions<'a> {
    pub target: &'a str,
    pub cpu: &'a str,
    pub release: bool,
    pub backend: Backend,
    pub technologies: Technologies,
    pub explain: bool,
}

impl<'a> BuildOptions<'a> {
    fn legacy(cpu: &'a str, release: bool, backend: Backend) -> Self {
        Self {
            target: DEFAULT_TARGET,
            cpu,
            release,
            backend,
            technologies: Technologies::default(),
            explain: false,
        }
    }
}

#[derive(Debug)]
pub enum CompileError {
    Diagnostic(Diag),
    Backend(String),
}

fn analyze(source: &str) -> Result<ir::Program, Diag> {
    let ast = syntax::parse(source)?;
    if let Some(import) = ast.imports.first() {
        return Err(Diag::new(
            "E_MODULE_PATH",
            import.span.clone(),
            "local imports need a source path",
        ));
    }
    analyze_program(
        ast,
        backend::pointer_bits(DEFAULT_TARGET).expect("valid default target"),
    )
}

fn analyze_program(ast: syntax::Program, pointer_bits: u8) -> Result<ir::Program, Diag> {
    let ir = semantic::lower(ast, pointer_bits)?;
    if pointer_bits == 32 {
        validate_narrow(&ir)?;
    }
    range::verify(&ir)?;
    Ok(ir)
}

pub fn check(source: &str) -> Result<(), Diag> {
    analyze(source).map(|_| ())
}

pub fn compile(source: &str, output: &Path, cpu: &str, release: bool) -> Result<(), CompileError> {
    let ir = analyze(source).map_err(CompileError::Diagnostic)?;
    emit(
        ir,
        output,
        BuildOptions::legacy(cpu, release, Backend::Native),
    )
    .map_err(CompileError::Backend)
}

pub fn check_source_at(entry: &Path, source: &str) -> Result<(), String> {
    check_source_at_for_target(entry, source, DEFAULT_TARGET)
}

pub fn check_source_at_for_target(entry: &Path, source: &str, target: &str) -> Result<(), String> {
    analyze_at(entry, source, backend::pointer_bits(target)?).map(|_| ())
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
    compile_source_at_with_options(
        entry,
        source,
        output,
        BuildOptions::legacy(cpu, release, backend),
    )
}

pub fn compile_source_at_with_options(
    entry: &Path,
    source: &str,
    output: &Path,
    options: BuildOptions<'_>,
) -> Result<(), String> {
    let ir = analyze_at(entry, source, backend::pointer_bits(options.target)?)?;
    emit(ir, output, options).map_err(|message| format!("{}: error: {message}", entry.display()))
}

fn analyze_at(entry: &Path, source: &str, bits: u8) -> Result<ir::Program, String> {
    let loaded = modules::load(entry, source).map_err(|e| e.to_string())?;
    analyze_program(loaded.program, bits).map_err(|e| loaded.sources.render(&e))
}

fn validate_narrow(program: &ir::Program) -> Result<(), Diag> {
    use ir::{Expr, Kind, Op, OptionalTy, Term, Ty};
    fn ty(value: Ty, span: &std::ops::Range<usize>) -> Result<(), Diag> {
        if matches!(
            value,
            Ty::F64
                | Ty::Int { bits: 64, .. }
                | Ty::Optional(OptionalTy::Int { bits: 64, .. } | OptionalTy::F64)
        ) {
            return Err(Diag::new(
                "E_TARGET_TYPE",
                span.clone(),
                format!(
                    "{value} is not implemented on i686; use a 64-bit target, or a supported narrower type"
                ),
            ));
        }
        if let Ty::Array { element, .. } = value {
            return ty(element.value(), span);
        }
        Ok(())
    }
    fn expr(e: &Expr) -> Result<(), Diag> {
        ty(e.ty, &e.span)?;
        match &e.kind {
            Kind::Print(args) | Kind::Call(_, args) | Kind::Record(args) => {
                for arg in args {
                    expr(arg)?;
                }
            }
            Kind::Some(a)
            | Kind::IsSome(a)
            | Kind::Payload(a)
            | Kind::Convert(a)
            | Kind::Field(a, _)
            | Kind::ArrayFill(a, _)
            | Kind::ArrayGet(_, a)
            | Kind::ArrayPush(_, a)
            | Kind::ArgAt { index: a, .. }
            | Kind::ProcessRun { executable: a, .. }
            | Kind::Unary(_, a) => expr(a)?,
            Kind::Binary(_, a, b) | Kind::Checked(_, a, b) | Kind::ArraySet(_, a, b) => {
                expr(a)?;
                expr(b)?;
            }
            Kind::Select(c, a, b) => {
                expr(c)?;
                expr(a)?;
                expr(b)?;
            }
            _ => {}
        }
        Ok(())
    }
    for f in &program.functions {
        ty(f.ret, &f.span)?;
        for &local in &f.locals {
            ty(local, &f.span)?;
        }
        for block in &f.blocks {
            for op in &block.ops {
                let (Op::Set(_, e) | Op::Eval(e)) = op;
                expr(e)?;
            }
            if let Term::Branch(e, ..) | Term::Return(Some(e)) = &block.end {
                expr(e)?;
            }
        }
    }
    Ok(())
}

fn emit(mut ir: ir::Program, output: &Path, options: BuildOptions<'_>) -> Result<(), String> {
    let selected = options
        .technologies
        .union(Technologies::legacy(options.release));
    let mut report = technology::Report::default();
    optimize::run(&mut ir, selected, &mut report);
    backend::emit(&ir, output, options, selected, &mut report)?;
    if options.explain {
        eprintln!("{}", report.explain(selected));
    }
    Ok(())
}
