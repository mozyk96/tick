use super::{LINUX_X64 as TARGET, Target as LinkTarget, link};
use crate::ir::{Expr, Kind, Op, OptionalTy, Program, Term, Ty};
use crate::syntax::{Bin, Un};
use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{
    AbiParam, Block, BlockArg, InstBuilder, MemFlagsData, Signature, StackSlotData, StackSlotKind,
    TrapCode, Type, UserFuncName, Value, types,
};
use cranelift_codegen::{isa, settings, settings::Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Variable};
use cranelift_module::{DataDescription, DataId, FuncId, Linkage, Module, default_libcall_names};
use cranelift_object::{ObjectBuilder, ObjectModule};
use std::collections::HashMap;
use std::path::Path;
use target_lexicon::{Architecture, BinaryFormat, Environment, OperatingSystem, Triple};

const PTR: Type = types::I64;

enum Cpu {
    Generic,
    Native,
}

struct Target {
    triple: Triple,
    cpu: Cpu,
}

impl Target {
    fn select(target: &str, cpu: &str) -> Result<Self, String> {
        let triple = target
            .parse::<Triple>()
            .ok()
            .filter(|triple| {
                triple.architecture == Architecture::X86_64
                    && triple.operating_system == OperatingSystem::Linux
                    && triple.environment == Environment::Gnu
                    && triple.binary_format == BinaryFormat::Elf
            })
            .ok_or_else(|| format!("unsupported target {target:?}; expected {TARGET}"))?;
        let cpu = match cpu {
            "generic" => Cpu::Generic,
            "native" => Cpu::Native,
            _ => {
                return Err(format!(
                    "unsupported CPU {cpu:?}; expected generic or native"
                ));
            }
        };
        if !cfg!(all(
            target_arch = "x86_64",
            target_os = "linux",
            target_env = "gnu"
        )) {
            return Err(format!(
                "native linking for {TARGET} requires a {TARGET} host"
            ));
        }
        Ok(Self { triple, cpu })
    }
}

pub fn emit(program: &Program, output: &Path, cpu: &str, release: bool) -> Result<(), String> {
    let target = Target::select(TARGET, cpu)?;
    let mut flags = settings::builder();
    flags.set("is_pic", "true").map_err(|err| err.to_string())?;
    flags
        .set("opt_level", if release { "speed" } else { "none" })
        .map_err(|err| err.to_string())?;
    let isa_builder = match target.cpu {
        Cpu::Native => cranelift_native::builder().map_err(str::to_owned)?,
        Cpu::Generic => isa::lookup(target.triple).map_err(|err| err.to_string())?,
    };
    let isa = isa_builder
        .finish(settings::Flags::new(flags))
        .map_err(|err| err.to_string())?;
    let object =
        ObjectBuilder::new(isa, "tick", default_libcall_names()).map_err(|err| err.to_string())?;
    let mut module = ObjectModule::new(object);
    let mut functions = Vec::with_capacity(program.functions.len());
    for (index, function) in program.functions.iter().enumerate() {
        let mut signature = module.make_signature();
        for &ty in &function.params {
            signature
                .params
                .extend(abi_types(ty)?.iter().copied().map(AbiParam::new));
        }
        signature
            .returns
            .extend(abi_types(function.ret)?.iter().copied().map(AbiParam::new));
        if signature.returns.len() > 2 {
            // Optional text needs three integer return registers. Tick functions are local,
            // so use Cranelift's internal ABI without changing the libc or main signatures.
            signature.call_conv = isa::CallConv::Tail;
        }
        let id = module
            .declare_function(&format!("tick_fn_{index}"), Linkage::Local, &signature)
            .map_err(|err| err.to_string())?;
        functions.push((id, signature));
    }
    let runtime = Runtime::declare(&mut module)?;
    let mut data = HashMap::new();
    for (function, (id, signature)) in program.functions.iter().zip(&functions) {
        let mut context = module.make_context();
        context.func.name = UserFuncName::user(0, id.as_u32());
        context.func.signature = signature.clone();
        let mut builder_context = FunctionBuilderContext::new();
        let builder = FunctionBuilder::new(&mut context.func, &mut builder_context);
        Lowering {
            module: &mut module,
            builder,
            functions: &functions,
            runtime: &runtime,
            data: &mut data,
            buffers: Vec::new(),
            heap_text: program.heap_text,
            record_text: &program.record_text,
        }
        .function(function)
        .map_err(|err| format!("function {}: {err}", function.name))?;
        module
            .define_function(*id, &mut context)
            .map_err(|err| format!("function {}: {err:#}", function.name))?;
    }
    define_main(&mut module, program, &functions)?;
    let object = module.finish().emit().map_err(|err| err.to_string())?;
    link(&object, output, TARGET, LinkTarget::Linux64)
}

fn abi_types(ty: Ty) -> Result<&'static [Type], String> {
    match ty {
        Ty::Bool | Ty::Int { bits: 8, .. } => Ok(&[types::I8]),
        Ty::Int { bits: 16, .. } => Ok(&[types::I16]),
        Ty::Int { bits: 32, .. } => Ok(&[types::I32]),
        Ty::Int { bits: 64, .. } => Ok(&[types::I64]),
        Ty::F32 => Ok(&[types::F32]),
        Ty::F64 => Ok(&[types::F64]),
        Ty::Text => Ok(&[PTR, PTR]),
        Ty::ByteRef { .. } => Ok(&[PTR]),
        Ty::Array {
            access: crate::ir::ArrayAccess::Local,
            ..
        } => Ok(&[]),
        Ty::Array { .. } => Ok(&[PTR]),
        Ty::Record { words, .. } => {
            const PARTS: [Type; crate::ir::MAX_RECORD_WORDS as usize] =
                [PTR; crate::ir::MAX_RECORD_WORDS as usize];
            Ok(&PARTS[..usize::from(words)])
        }
        Ty::Optional(OptionalTy::Text) => Ok(&[types::I8, PTR, PTR]),
        Ty::Optional(OptionalTy::Bool) => Ok(&[types::I8, types::I8]),
        Ty::Optional(OptionalTy::F32) => Ok(&[types::I8, types::F32]),
        Ty::Optional(OptionalTy::F64) => Ok(&[types::I8, types::F64]),
        Ty::Optional(OptionalTy::Record { .. }) => {
            const PARTS: [Type; crate::ir::MAX_RECORD_WORDS as usize + 1] = {
                let mut parts = [PTR; crate::ir::MAX_RECORD_WORDS as usize + 1];
                parts[0] = types::I8;
                parts
            };
            Ok(&PARTS[..usize::from(ty.words())])
        }
        Ty::Optional(OptionalTy::Int { bits: 8, .. }) => Ok(&[types::I8, types::I8]),
        Ty::Optional(OptionalTy::Int { bits: 16, .. }) => Ok(&[types::I8, types::I16]),
        Ty::Optional(OptionalTy::Int { bits: 32, .. }) => Ok(&[types::I8, types::I32]),
        Ty::Optional(OptionalTy::Int { bits: 64, .. }) => Ok(&[types::I8, types::I64]),
        Ty::Void | Ty::Bytes(_) => Ok(&[]),
        Ty::Int { bits, .. } | Ty::Optional(OptionalTy::Int { bits, .. }) => Err(format!(
            "{bits}-bit integers are unsupported by the backend"
        )),
    }
}

struct Runtime {
    stdout: DataId,
    fwrite: FuncId,
    read: FuncId,
    open: FuncId,
    write: FuncId,
    close: FuncId,
    realloc: FuncId,
    free: FuncId,
    malloc: FuncId,
    memcpy: FuncId,
    strlen: FuncId,
    putchar: FuncId,
    strfromf: FuncId,
    strfromd: FuncId,
}

impl Runtime {
    fn declare(module: &mut ObjectModule) -> Result<Self, String> {
        let stdout = module
            .declare_data("stdout", Linkage::Import, true, false)
            .map_err(|err| err.to_string())?;
        let mut free_sig = module.make_signature();
        free_sig.params.push(AbiParam::new(PTR));
        let free = module
            .declare_function("free", Linkage::Import, &free_sig)
            .map_err(|err| err.to_string())?;
        Ok(Self {
            stdout,
            fwrite: import(module, "fwrite", &[PTR, PTR, PTR, PTR], PTR)?,
            read: import(module, "read", &[types::I32, PTR, PTR], PTR)?,
            open: import(module, "open", &[PTR, types::I32, types::I32], types::I32)?,
            write: import(module, "write", &[types::I32, PTR, PTR], PTR)?,
            close: import(module, "close", &[types::I32], types::I32)?,
            realloc: import(module, "realloc", &[PTR, PTR], PTR)?,
            free,
            malloc: import(module, "malloc", &[PTR], PTR)?,
            memcpy: import(module, "memcpy", &[PTR, PTR, PTR], PTR)?,
            strlen: import(module, "strlen", &[PTR], PTR)?,
            putchar: import(module, "putchar", &[types::I32], types::I32)?,
            strfromf: import(module, "strfromf", &[PTR, PTR, PTR, types::F32], types::I32)?,
            strfromd: import(module, "strfromd", &[PTR, PTR, PTR, types::F64], types::I32)?,
        })
    }
}

fn import(
    module: &mut ObjectModule,
    name: &str,
    params: &[Type],
    result: Type,
) -> Result<FuncId, String> {
    let mut signature = module.make_signature();
    signature
        .params
        .extend(params.iter().copied().map(AbiParam::new));
    signature.returns.push(AbiParam::new(result));
    module
        .declare_function(name, Linkage::Import, &signature)
        .map_err(|err| err.to_string())
}

fn define_main(
    module: &mut ObjectModule,
    program: &Program,
    functions: &[(FuncId, Signature)],
) -> Result<(), String> {
    let (entry, _) = functions
        .get(program.entry)
        .ok_or("program has no entry function")?;
    let function = &program.functions[program.entry];
    if function.params.len() != 2 * usize::from(program.process_args)
        || !matches!(function.ret, Ty::Void | crate::ir::I32)
    {
        return Err("entry function must take no parameters and return void or i32".into());
    }
    let mut signature = module.make_signature();
    if program.process_args {
        signature
            .params
            .extend([AbiParam::new(types::I32), AbiParam::new(PTR)]);
    }
    signature.returns.push(AbiParam::new(types::I32));
    let main = module
        .declare_function("main", Linkage::Export, &signature)
        .map_err(|err| err.to_string())?;
    let mut context = module.make_context();
    context.func.name = UserFuncName::user(0, main.as_u32());
    context.func.signature = signature;
    let mut builder_context = FunctionBuilderContext::new();
    let mut builder = FunctionBuilder::new(&mut context.func, &mut builder_context);
    let block = builder.create_block();
    builder.append_block_params_for_function_params(block);
    builder.switch_to_block(block);
    let callee = module.declare_func_in_func(*entry, builder.func);
    let mut args = Vec::new();
    if program.process_args {
        let argc = builder.block_params(block)[0];
        let argv = builder.block_params(block)[1];
        let count = builder.ins().uextend(PTR, argc);
        let previous = builder.ins().iadd_imm_s(count, -1);
        let user = builder.ins().select(argc, previous, count);
        args.extend([user, builder.ins().iadd_imm_u(argv, 8)]);
    }
    let call = builder.ins().call(callee, &args);
    let status = if function.ret == Ty::Void {
        builder.ins().iconst(types::I32, 0)
    } else {
        builder.inst_results(call)[0]
    };
    builder.ins().return_(&[status]);
    builder.seal_all_blocks();
    builder.finalize(module.target_config());
    module
        .define_function(main, &mut context)
        .map_err(|err| format!("entry point: {err:#}"))
}

type Locals = Vec<Vec<Variable>>;

struct Lowering<'a, 'builder> {
    module: &'a mut ObjectModule,
    builder: FunctionBuilder<'builder>,
    functions: &'a [(FuncId, Signature)],
    runtime: &'a Runtime,
    data: &'a mut HashMap<Vec<u8>, DataId>,
    buffers: Vec<Option<Value>>,
    heap_text: bool,
    record_text: &'a [Vec<u16>],
}

impl Lowering<'_, '_> {
    fn function(mut self, function: &crate::ir::Function) -> Result<(), String> {
        let locals: Locals = function
            .locals
            .iter()
            .map(|&ty| {
                Ok(abi_types(ty)?
                    .iter()
                    .map(|&part| self.builder.declare_var(part))
                    .collect())
            })
            .collect::<Result<_, String>>()?;
        let blocks: Vec<_> = function
            .blocks
            .iter()
            .map(|_| self.builder.create_block())
            .collect();
        let start = self.builder.create_block();
        self.builder.append_block_params_for_function_params(start);
        self.builder.switch_to_block(start);
        self.buffers = function
            .locals
            .iter()
            .map(|ty| ty.storage_bytes(8).map(|bytes| self.buffer(bytes)))
            .collect();
        let params = self.builder.block_params(start).to_vec();
        for (&var, value) in locals
            .iter()
            .take(function.params.len())
            .flatten()
            .zip(params)
        {
            self.builder.def_var(var, value);
        }
        for (&ty, vars) in function
            .locals
            .iter()
            .zip(&locals)
            .skip(function.params.len())
        {
            if self.managed(ty) {
                for (&ty, &var) in abi_types(ty)?.iter().zip(vars) {
                    let value = self.zero(ty);
                    self.builder.def_var(var, value);
                }
            }
        }
        self.builder.ins().jump(blocks[0], &[]);

        for (block, &label) in function.blocks.iter().zip(&blocks) {
            self.builder.switch_to_block(label);
            for op in &block.ops {
                match op {
                    Op::Set(index, expr) if matches!(expr.kind, Kind::ZeroBytes) => {
                        let Ty::Bytes(len) = expr.ty else {
                            return Err("expected buffer storage".into());
                        };
                        let addr = self.buffers[*index].ok_or("expected buffer slot")?;
                        let zero = self.builder.ins().iconst(types::I64, 0);
                        for offset in (0..len as i32).step_by(8) {
                            self.builder
                                .ins()
                                .store(MemFlagsData::new(), zero, addr, offset);
                        }
                    }
                    Op::Set(index, expr) if matches!(expr.kind, Kind::ArrayNew) => {
                        let addr = self.buffers[*index].ok_or("expected array slot")?;
                        let zero = self.builder.ins().iconst(PTR, 0);
                        for offset in [0, 8, 16] {
                            self.builder
                                .ins()
                                .store(MemFlagsData::new(), zero, addr, offset);
                        }
                    }
                    Op::Set(index, expr) if matches!(expr.kind, Kind::ArrayFill(..)) => {
                        let Kind::ArrayFill(value, len) = &expr.kind else {
                            unreachable!()
                        };
                        let addr = self.buffers[*index].ok_or("expected array slot")?;
                        let mut values = self.expr(value, &locals)?;
                        let (stride, count) = if matches!(expr.ty, Ty::Bytes(_)) {
                            let byte = self.builder.ins().uextend(PTR, values[0]);
                            let splat = self.builder.ins().iconst(PTR, 0x0101_0101_0101_0101);
                            values[0] = self.builder.ins().imul(byte, splat);
                            (8, len.div_ceil(8))
                        } else {
                            (i32::from(value.ty.words()) * 8, *len)
                        };
                        for i in 0..count as i32 {
                            self.text_refs(value.ty, &values, true);
                            for (part, &value) in values.iter().enumerate() {
                                self.builder.ins().store(
                                    MemFlagsData::new(),
                                    value,
                                    addr,
                                    i * stride + part as i32 * 8,
                                );
                            }
                        }
                        self.text_refs(value.ty, &values, false);
                    }
                    Op::Set(index, expr) => {
                        let values = self.expr(expr, &locals)?;
                        if self.managed(expr.ty) {
                            let previous = self.local(*index, &locals);
                            self.text_refs(expr.ty, &previous, false);
                        }
                        for (&var, value) in locals[*index].iter().zip(values) {
                            self.builder.def_var(var, value);
                        }
                    }
                    Op::Eval(expr) => {
                        let values = self.expr(expr, &locals)?;
                        self.text_refs(expr.ty, &values, false);
                    }
                }
            }
            match &block.end {
                Term::Jump(target) => {
                    self.builder.ins().jump(blocks[*target], &[]);
                }
                Term::Branch(expr, yes, no) => {
                    let cond = self.expr(expr, &locals)?[0];
                    self.builder
                        .ins()
                        .brif(cond, blocks[*yes], &[], blocks[*no], &[]);
                }
                Term::Return(expr) => {
                    let values = match expr {
                        Some(expr) => self.expr(expr, &locals)?,
                        None => Vec::new(),
                    };
                    self.builder.ins().return_(&values);
                }
                Term::Unreachable => {
                    self.builder.ins().trap(TrapCode::unwrap_user(1));
                }
            }
        }
        self.builder.seal_all_blocks();
        self.builder.finalize(self.module.target_config());
        Ok(())
    }

    fn expr(&mut self, expr: &Expr, locals: &Locals) -> Result<Vec<Value>, String> {
        let value = match &expr.kind {
            Kind::Int(value) => self
                .builder
                .ins()
                .iconst(abi_types(expr.ty)?[0], *value as i64),
            Kind::Float(value) if expr.ty == Ty::F32 => self.builder.ins().f32const(*value as f32),
            Kind::Float(value) => self.builder.ins().f64const(*value),
            Kind::Bool(value) => self.builder.ins().iconst(types::I8, i64::from(*value)),
            Kind::Text(text) => {
                let (ptr, len) = if self.heap_text {
                    let mut literal = vec![0; 8];
                    literal.extend_from_slice(text.as_bytes());
                    let (base, _) = self.text(&literal)?;
                    (
                        self.builder.ins().iadd_imm_u(base, 8),
                        self.builder.ins().iconst(PTR, text.len() as i64),
                    )
                } else {
                    self.text(text.as_bytes())?
                };
                return Ok(vec![ptr, len]);
            }
            Kind::TextLen(text) => {
                let values = self.expr(text, locals)?;
                self.text_refs(text.ty, &values, false);
                values[1]
            }
            Kind::TextByte(text, index) => {
                let text = self.expr(text, locals)?;
                let index = self.expr(index, locals)?[0];
                let valid = self
                    .builder
                    .ins()
                    .icmp(IntCC::UnsignedLessThan, index, text[1]);
                let read = self.builder.create_block();
                let merge = self.builder.create_block();
                let byte = self.builder.append_block_param(merge, types::I8);
                let zero = self.builder.ins().iconst(types::I8, 0);
                self.builder
                    .ins()
                    .brif(valid, read, &[], merge, &[zero.into()]);
                self.builder.switch_to_block(read);
                let addr = self.builder.ins().iadd(text[0], index);
                let loaded = self
                    .builder
                    .ins()
                    .load(types::I8, MemFlagsData::new(), addr, 0);
                self.builder.ins().jump(merge, &[loaded.into()]);
                self.builder.switch_to_block(merge);
                self.text_refs(Ty::Text, &text, false);
                return Ok(vec![valid, byte]);
            }
            Kind::ZeroBytes => return Err("buffer initialization must target a local".into()),
            Kind::BorrowBytes(buffer) => self.buffer_address(*buffer, locals)?,
            Kind::WriteBytes(buffer) => {
                let ptr = self.buffer_address(*buffer, locals)?;
                let len = self.builder.ins().iconst(PTR, i64::from(buffer.len));
                let written = self.fwrite_stdout(ptr, len);
                self.builder.ins().icmp(IntCC::Equal, written, len)
            }
            Kind::FileOpen(path, create) => {
                let flags = self.expr(create, locals)?[0];
                let ptr = self.buffer_address(*path, locals)?;
                let last = self.builder.ins().iconst(PTR, i64::from(path.len - 1));
                let last = self.builder.ins().iadd(ptr, last);
                let byte = self
                    .builder
                    .ins()
                    .load(types::I8, MemFlagsData::new(), last, 0);
                let terminated = self.builder.ins().icmp_imm_u(IntCC::Equal, byte, 0);
                let open = self.builder.create_block();
                let merge = self.builder.create_block();
                self.builder.append_block_param(merge, PTR);
                let invalid = self.builder.ins().iconst(PTR, -1);
                self.builder
                    .ins()
                    .brif(terminated, open, &[], merge, &[invalid.into()]);
                self.builder.switch_to_block(open);
                let o_rdonly = self.builder.ins().iconst(types::I32, 0);
                let o_create = self.builder.ins().iconst(types::I32, 0x241);
                let flags = self.builder.ins().select(flags, o_create, o_rdonly);
                let mode = self.builder.ins().iconst(types::I32, 0o644);
                let descriptor = self.call(self.runtime.open, &[ptr, flags, mode])[0];
                let descriptor = self.builder.ins().sextend(PTR, descriptor);
                self.builder.ins().jump(merge, &[descriptor.into()]);
                self.builder.switch_to_block(merge);
                let fd = self.builder.block_params(merge)[0];
                let valid = self
                    .builder
                    .ins()
                    .icmp_imm_s(IntCC::SignedGreaterThanOrEqual, fd, 0);
                return Ok(vec![valid, fd]);
            }
            Kind::FileTransfer {
                write,
                fd,
                buffer,
                offset,
                count,
            } => {
                let fd = self.expr(fd, locals)?[0];
                let offset = self.expr(offset, locals)?[0];
                let count = self.expr(count, locals)?[0];
                let len = self.builder.ins().iconst(PTR, i64::from(buffer.len));
                let offset_ok =
                    self.builder
                        .ins()
                        .icmp(IntCC::UnsignedLessThanOrEqual, offset, len);
                let remaining = self.builder.ins().isub(len, offset);
                let count_ok =
                    self.builder
                        .ins()
                        .icmp(IntCC::UnsignedLessThanOrEqual, count, remaining);
                let in_bounds = self.builder.ins().band(offset_ok, count_ok);
                let transfer = self.builder.create_block();
                let merge = self.builder.create_block();
                self.builder.append_block_param(merge, PTR);
                let invalid = self.builder.ins().iconst(PTR, -1);
                self.builder
                    .ins()
                    .brif(in_bounds, transfer, &[], merge, &[invalid.into()]);
                self.builder.switch_to_block(transfer);
                let ptr = self.buffer_address(*buffer, locals)?;
                let ptr = self.builder.ins().iadd(ptr, offset);
                let fd32 = self.builder.ins().ireduce(types::I32, fd);
                let callee = if *write {
                    self.runtime.write
                } else {
                    self.runtime.read
                };
                let count = self.call(callee, &[fd32, ptr, count])[0];
                self.builder.ins().jump(merge, &[count.into()]);
                self.builder.switch_to_block(merge);
                let count = self.builder.block_params(merge)[0];
                let valid =
                    self.builder
                        .ins()
                        .icmp_imm_s(IntCC::SignedGreaterThanOrEqual, count, 0);
                let zero = self.builder.ins().iconst(PTR, 0);
                let count = self.builder.ins().select(valid, count, zero);
                return Ok(vec![valid, count]);
            }
            Kind::ProcessRun { .. } => {
                return Err("process_run is only implemented in the native backend".into());
            }
            Kind::FileClose(fd) => {
                let fd = self.expr(fd, locals)?[0];
                let fd = self.builder.ins().ireduce(types::I32, fd);
                let status = self.call(self.runtime.close, &[fd])[0];
                self.builder.ins().icmp_imm_s(IntCC::Equal, status, 0)
            }
            Kind::ReadBytes(buffer) => {
                let ptr = self.buffer_address(*buffer, locals)?;
                let fd = self.builder.ins().iconst(types::I32, 0);
                let len = self.builder.ins().iconst(PTR, i64::from(buffer.len));
                let count = self.call(self.runtime.read, &[fd, ptr, len])[0];
                let valid = self
                    .builder
                    .ins()
                    .icmp(IntCC::UnsignedLessThanOrEqual, count, len);
                let zero = self.builder.ins().iconst(PTR, 0);
                let count = self.builder.ins().select(valid, count, zero);
                return Ok(vec![valid, count]);
            }
            Kind::BufferByte(buffer, index) | Kind::BufferSet(buffer, index, _) => {
                let index = self.expr(index, locals)?[0];
                let stored = if let Kind::BufferSet(_, _, value) = &expr.kind {
                    Some(self.expr(value, locals)?[0])
                } else {
                    None
                };
                let valid = self.builder.ins().icmp_imm_u(
                    IntCC::UnsignedLessThan,
                    index,
                    i64::from(buffer.len),
                );
                let access = self.builder.create_block();
                let merge = self.builder.create_block();
                let addr = self.buffer_address(*buffer, locals)?;
                if let Some(stored) = stored {
                    self.builder.ins().brif(valid, access, &[], merge, &[]);
                    self.builder.switch_to_block(access);
                    let address = self.builder.ins().iadd(addr, index);
                    self.builder
                        .ins()
                        .store(MemFlagsData::new(), stored, address, 0);
                    self.builder.ins().jump(merge, &[]);
                    self.builder.switch_to_block(merge);
                    valid
                } else {
                    let byte = self.builder.append_block_param(merge, types::I8);
                    let zero = self.builder.ins().iconst(types::I8, 0);
                    self.builder
                        .ins()
                        .brif(valid, access, &[], merge, &[zero.into()]);
                    self.builder.switch_to_block(access);
                    let address = self.builder.ins().iadd(addr, index);
                    let loaded =
                        self.builder
                            .ins()
                            .load(types::I8, MemFlagsData::new(), address, 0);
                    self.builder.ins().jump(merge, &[loaded.into()]);
                    self.builder.switch_to_block(merge);
                    return Ok(vec![valid, byte]);
                }
            }
            Kind::None => {
                if expr.ty.inner().is_none() {
                    return Err("none requires an optional type".into());
                }
                return Ok(abi_types(expr.ty)?
                    .iter()
                    .map(|&ty| self.zero(ty))
                    .collect());
            }
            Kind::ArrayFill(..) | Kind::ArrayNew => {
                return Err("array initialization must target a local".into());
            }
            Kind::ArrayLen(array) => {
                let base = self.buffer_address(*array, locals)?;
                self.builder.ins().load(PTR, MemFlagsData::new(), base, 8)
            }
            Kind::ArrayPush(array, value) => self.array_push(*array, value, locals)?,
            Kind::ArrayDrop(array, element) => {
                self.array_drop(*array, *element, locals)?;
                return Ok(Vec::new());
            }
            Kind::TextFromUtf8(array, validate) => {
                return self.text_from_utf8(*array, *validate, locals);
            }
            Kind::ArgAt {
                index,
                count,
                argv,
                validate,
            } => {
                return self.arg_at(index, *count, *argv, *validate, locals);
            }
            Kind::ArrayGet(array, index) | Kind::ArraySet(array, index, _) => {
                let index = self.expr(index, locals)?[0];
                let (element, stored) = if let Kind::ArraySet(_, _, value) = &expr.kind {
                    (value.ty, Some(self.expr(value, locals)?))
                } else {
                    (expr.ty.inner().expect("array option"), None)
                };
                let base = self.buffer_address(*array, locals)?;
                let valid = if array.len == 0 {
                    let len = self.builder.ins().load(PTR, MemFlagsData::new(), base, 8);
                    self.builder.ins().icmp(IntCC::UnsignedLessThan, index, len)
                } else {
                    self.builder.ins().icmp_imm_u(
                        IntCC::UnsignedLessThan,
                        index,
                        i64::from(array.len),
                    )
                };
                let access = self.builder.create_block();
                let merge = self.builder.create_block();
                let mut results = vec![valid];
                let mut absent = Vec::new();
                if stored.is_none() {
                    for &ty in abi_types(element)? {
                        results.push(self.builder.append_block_param(merge, ty));
                        absent.push(self.zero(ty).into());
                    }
                }
                if let Some(values) = stored.as_ref().filter(|_| self.managed(element)) {
                    let rejected = self.builder.create_block();
                    self.builder.ins().brif(valid, access, &[], rejected, &[]);
                    self.builder.switch_to_block(rejected);
                    self.text_refs(element, values, false);
                    self.builder.ins().jump(merge, &[]);
                } else {
                    self.builder.ins().brif(valid, access, &[], merge, &absent);
                }
                self.builder.switch_to_block(access);
                let base = if array.len == 0 {
                    self.builder.ins().load(PTR, MemFlagsData::new(), base, 0)
                } else {
                    base
                };
                let stride = self
                    .builder
                    .ins()
                    .iconst(PTR, element.array_stride(8) as i64);
                let offset = self.builder.ins().imul(index, stride);
                let addr = self.builder.ins().iadd(base, offset);
                let mut loaded = Vec::new();
                if let Some(stored) = stored {
                    if self.managed(element) {
                        let previous = self.array_element(addr, element)?;
                        self.text_refs(element, &previous, false);
                    }
                    for (part, value) in stored.into_iter().enumerate() {
                        self.builder
                            .ins()
                            .store(MemFlagsData::new(), value, addr, part as i32 * 8);
                    }
                } else {
                    let values = self.array_element(addr, element)?;
                    self.text_refs(element, &values, true);
                    loaded.extend(values.into_iter().map(BlockArg::from));
                }
                self.builder.ins().jump(merge, &loaded);
                self.builder.switch_to_block(merge);
                return Ok(results);
            }
            Kind::Some(payload) => {
                let tag = self.builder.ins().iconst(types::I8, 1);
                let mut values = vec![tag];
                values.extend(self.expr(payload, locals)?);
                return Ok(values);
            }
            Kind::IsSome(option) => {
                let values = self.expr(option, locals)?;
                self.text_refs(option.ty, &values, false);
                values[0]
            }
            Kind::Payload(option) => {
                let mut values = self.expr(option, locals)?;
                values.remove(0);
                return Ok(values);
            }
            Kind::Local(index) | Kind::MoveLocal(index) => {
                let values = self.local(*index, locals);
                if matches!(expr.kind, Kind::Local(_)) {
                    self.text_refs(expr.ty, &values, true);
                }
                return Ok(values);
            }
            Kind::DropLocal(index, ty) => {
                let values = self.local(*index, locals);
                self.text_refs(*ty, &values, false);
                let zero = self.builder.ins().iconst(PTR, 0);
                for field in ty.text_slots(self.record_text) {
                    self.builder
                        .def_var(locals[*index][usize::from(field)], zero);
                }
                return Ok(Vec::new());
            }
            Kind::Record(fields) => {
                let mut parts = Vec::new();
                for field in fields {
                    let values = self.expr(field, locals)?;
                    for (value, &ty) in values.into_iter().zip(abi_types(field.ty)?) {
                        let (value, ty) = match ty {
                            types::F32 => (
                                self.builder
                                    .ins()
                                    .bitcast(types::I32, MemFlagsData::new(), value),
                                types::I32,
                            ),
                            types::F64 => (
                                self.builder
                                    .ins()
                                    .bitcast(types::I64, MemFlagsData::new(), value),
                                types::I64,
                            ),
                            _ => (value, ty),
                        };
                        parts.push(if ty == PTR {
                            value
                        } else {
                            self.builder.ins().uextend(PTR, value)
                        });
                    }
                }
                return Ok(parts);
            }
            Kind::Field(record, offset) => {
                let parts = self.expr(record, locals)?;
                let offset = usize::from(*offset);
                let mut values = Vec::new();
                for (&value, &ty) in parts[offset..].iter().zip(abi_types(expr.ty)?) {
                    values.push(match ty {
                        types::F32 => {
                            let bits = self.builder.ins().ireduce(types::I32, value);
                            self.builder.ins().bitcast(ty, MemFlagsData::new(), bits)
                        }
                        types::F64 => self.builder.ins().bitcast(ty, MemFlagsData::new(), value),
                        PTR => value,
                        _ => self.builder.ins().ireduce(ty, value),
                    });
                }
                self.text_refs(expr.ty, &values, true);
                self.text_refs(record.ty, &parts, false);
                return Ok(values);
            }
            Kind::Call(index, args) => {
                let mut values = Vec::new();
                for arg in args {
                    values.extend(self.expr(arg, locals)?);
                }
                return Ok(self.call(self.functions[*index].0, &values));
            }
            Kind::Print(parts) => {
                for part in parts {
                    let values = self.expr(part, locals)?;
                    self.write(part.ty, &values)?;
                    self.text_refs(part.ty, &values, false);
                }
                let newline = self.builder.ins().iconst(types::I32, i64::from(b'\n'));
                self.call(self.runtime.putchar, &[newline]);
                return Ok(Vec::new());
            }
            Kind::Unary(op, arg) => {
                let value = self.expr(arg, locals)?[0];
                match op {
                    Un::Neg if matches!(arg.ty, Ty::F32 | Ty::F64) => {
                        self.builder.ins().fneg(value)
                    }
                    Un::Neg => self.builder.ins().ineg(value),
                    Un::Not => self.builder.ins().icmp_imm_u(IntCC::Equal, value, 0),
                    Un::BitNot => self.builder.ins().bnot(value),
                }
            }
            Kind::Convert(arg) => {
                let (
                    Ty::Int { bits, .. },
                    Ty::Int {
                        bits: source_bits,
                        signed,
                    },
                ) = (expr.ty, arg.ty)
                else {
                    return Err("integer conversion requires integer types".into());
                };
                let dest = abi_types(expr.ty)?[0];
                let value = self.expr(arg, locals)?[0];
                match bits.cmp(&source_bits) {
                    std::cmp::Ordering::Less => self.builder.ins().ireduce(dest, value),
                    std::cmp::Ordering::Equal => value,
                    std::cmp::Ordering::Greater if signed => {
                        self.builder.ins().sextend(dest, value)
                    }
                    std::cmp::Ordering::Greater => self.builder.ins().uextend(dest, value),
                }
            }
            Kind::Binary(op @ (Bin::And | Bin::Or), lhs, rhs) => {
                let lhs = self.expr(lhs, locals)?[0];
                let rhs_block = self.builder.create_block();
                let merge = self.builder.create_block();
                let result = self.builder.append_block_param(merge, types::I8);
                let shortcut = [BlockArg::from(lhs)];
                if matches!(op, Bin::And) {
                    self.builder
                        .ins()
                        .brif(lhs, rhs_block, &[], merge, &shortcut);
                } else {
                    self.builder
                        .ins()
                        .brif(lhs, merge, &shortcut, rhs_block, &[]);
                }
                self.builder.switch_to_block(rhs_block);
                let rhs = self.expr(rhs, locals)?[0];
                self.builder.ins().jump(merge, &[rhs.into()]);
                self.builder.switch_to_block(merge);
                result
            }
            Kind::Binary(op, lhs, rhs) => {
                let left = self.expr(lhs, locals)?[0];
                let right = self.expr(rhs, locals)?[0];
                self.binary(*op, lhs.ty, left, right)?
            }
            Kind::Checked(op, lhs, rhs) => {
                let left = self.expr(lhs, locals)?[0];
                let right = self.expr(rhs, locals)?[0];
                return self.checked_arithmetic(*op, lhs.ty, left, right);
            }
            Kind::Select(cond, yes, no) => {
                let condition = self.expr(cond, locals)?[0];
                let then_block = self.builder.create_block();
                let else_block = self.builder.create_block();
                let merge = self.builder.create_block();
                let results = abi_types(expr.ty)?
                    .iter()
                    .map(|&ty| self.builder.append_block_param(merge, ty))
                    .collect();
                self.builder
                    .ins()
                    .brif(condition, then_block, &[], else_block, &[]);
                self.select_arm(then_block, yes, merge, locals)?;
                self.select_arm(else_block, no, merge, locals)?;
                self.builder.switch_to_block(merge);
                return Ok(results);
            }
        };
        Ok(vec![value])
    }

    fn managed(&self, ty: Ty) -> bool {
        self.heap_text && ty.text_slots(self.record_text).next().is_some()
    }

    fn local(&mut self, index: usize, locals: &Locals) -> Vec<Value> {
        locals[index]
            .iter()
            .map(|&var| self.builder.use_var(var))
            .collect()
    }

    fn text_refs(&mut self, ty: Ty, values: &[Value], retain: bool) {
        if !self.managed(ty) {
            return;
        }
        for field in ty.text_slots(self.record_text) {
            let ptr = values[usize::from(field)];
            let live = self.builder.create_block();
            let update = self.builder.create_block();
            let done = self.builder.create_block();
            self.builder.ins().brif(ptr, live, &[], done, &[]);
            self.builder.switch_to_block(live);
            let count = self.builder.ins().load(PTR, MemFlagsData::new(), ptr, -8);
            self.builder.ins().brif(count, update, &[], done, &[]);
            self.builder.switch_to_block(update);
            let next = self
                .builder
                .ins()
                .iadd_imm_s(count, if retain { 1 } else { -1 });
            self.builder.ins().store(MemFlagsData::new(), next, ptr, -8);
            if retain {
                self.builder.ins().jump(done, &[]);
            } else {
                let free = self.builder.create_block();
                self.builder.ins().brif(next, done, &[], free, &[]);
                self.builder.switch_to_block(free);
                let header = self.builder.ins().iadd_imm_s(ptr, -8);
                self.call(self.runtime.free, &[header]);
                self.builder.ins().jump(done, &[]);
            }
            self.builder.switch_to_block(done);
        }
    }

    fn array_element(&mut self, address: Value, element: Ty) -> Result<Vec<Value>, String> {
        Ok(abi_types(element)?
            .iter()
            .enumerate()
            .map(|(part, &ty)| {
                self.builder
                    .ins()
                    .load(ty, MemFlagsData::new(), address, part as i32 * 8)
            })
            .collect())
    }

    fn array_drop(
        &mut self,
        array: crate::ir::Buffer,
        element: Ty,
        locals: &Locals,
    ) -> Result<(), String> {
        let base = self.buffer_address(array, locals)?;
        let (pointer, len) = if array.len == 0 {
            (
                self.builder.ins().load(PTR, MemFlagsData::new(), base, 0),
                self.builder.ins().load(PTR, MemFlagsData::new(), base, 8),
            )
        } else {
            (base, self.builder.ins().iconst(PTR, i64::from(array.len)))
        };
        if self.managed(element) {
            let check = self.builder.create_block();
            let drop = self.builder.create_block();
            let done = self.builder.create_block();
            let cursor = self.builder.append_block_param(check, PTR);
            let count = self.builder.append_block_param(check, PTR);
            self.builder
                .ins()
                .jump(check, &[pointer.into(), len.into()]);
            self.builder.switch_to_block(check);
            self.builder.ins().brif(count, drop, &[], done, &[]);
            self.builder.switch_to_block(drop);
            let values = self.array_element(cursor, element)?;
            self.text_refs(element, &values, false);
            let next = self
                .builder
                .ins()
                .iadd_imm_u(cursor, element.array_stride(8) as i64);
            let remaining = self.builder.ins().iadd_imm_s(count, -1);
            self.builder
                .ins()
                .jump(check, &[next.into(), remaining.into()]);
            self.builder.switch_to_block(done);
        }
        if array.len == 0 {
            self.call(self.runtime.free, &[pointer]);
        }
        Ok(())
    }

    fn text_from_utf8(
        &mut self,
        array: crate::ir::Buffer,
        validate: usize,
        locals: &Locals,
    ) -> Result<Vec<Value>, String> {
        let base = self.buffer_address(array, locals)?;
        let (descriptor, bytes, len) = if array.len == 0 {
            (
                base,
                self.builder.ins().load(PTR, MemFlagsData::new(), base, 0),
                self.builder.ins().load(PTR, MemFlagsData::new(), base, 8),
            )
        } else {
            let descriptor = self.buffer(24);
            let len = self.builder.ins().iconst(PTR, i64::from(array.len));
            self.builder
                .ins()
                .store(MemFlagsData::new(), base, descriptor, 0);
            self.builder
                .ins()
                .store(MemFlagsData::new(), len, descriptor, 8);
            self.builder
                .ins()
                .store(MemFlagsData::new(), len, descriptor, 16);
            (descriptor, base, len)
        };
        self.copy_utf8(descriptor, bytes, len, validate)
    }

    fn arg_at(
        &mut self,
        index: &Expr,
        count: usize,
        argv: usize,
        validate: usize,
        locals: &Locals,
    ) -> Result<Vec<Value>, String> {
        let index = self.expr(index, locals)?[0];
        let count = self.builder.use_var(locals[count][0]);
        let argv = self.builder.use_var(locals[argv][0]);
        let valid = self
            .builder
            .ins()
            .icmp(IntCC::UnsignedLessThan, index, count);
        let read = self.builder.create_block();
        let merge = self.builder.create_block();
        let result: Vec<_> = [types::I8, PTR, PTR]
            .into_iter()
            .map(|ty| self.builder.append_block_param(merge, ty))
            .collect();
        let no = self.builder.ins().iconst(types::I8, 0);
        let zero = self.builder.ins().iconst(PTR, 0);
        self.builder.ins().brif(
            valid,
            read,
            &[],
            merge,
            &[no.into(), zero.into(), zero.into()],
        );
        self.builder.switch_to_block(read);
        let word = self.builder.ins().iconst(PTR, 8);
        let offset = self.builder.ins().imul(index, word);
        let address = self.builder.ins().iadd(argv, offset);
        let bytes = self
            .builder
            .ins()
            .load(PTR, MemFlagsData::new(), address, 0);
        let len = self.call(self.runtime.strlen, &[bytes])[0];
        let descriptor = self.buffer(24);
        self.builder
            .ins()
            .store(MemFlagsData::new(), bytes, descriptor, 0);
        self.builder
            .ins()
            .store(MemFlagsData::new(), len, descriptor, 8);
        self.builder
            .ins()
            .store(MemFlagsData::new(), len, descriptor, 16);
        let values = self.copy_utf8(descriptor, bytes, len, validate)?;
        let args: Vec<_> = values.into_iter().map(BlockArg::from).collect();
        self.builder.ins().jump(merge, &args);
        self.builder.switch_to_block(merge);
        Ok(result)
    }

    fn copy_utf8(
        &mut self,
        descriptor: Value,
        bytes: Value,
        len: Value,
        validate: usize,
    ) -> Result<Vec<Value>, String> {
        let valid = self.call(self.functions[validate].0, &[descriptor])[0];
        let fits = self
            .builder
            .ins()
            .icmp_imm_u(IntCC::UnsignedLessThanOrEqual, len, i64::MAX - 8);
        let ready = self.builder.ins().band(valid, fits);
        let allocate = self.builder.create_block();
        let init = self.builder.create_block();
        let copy = self.builder.create_block();
        let present = self.builder.create_block();
        let merge = self.builder.create_block();
        let result: Vec<_> = [types::I8, PTR, PTR]
            .into_iter()
            .map(|ty| self.builder.append_block_param(merge, ty))
            .collect();
        let no = self.builder.ins().iconst(types::I8, 0);
        let zero = self.builder.ins().iconst(PTR, 0);
        let absent = [no.into(), zero.into(), zero.into()];
        self.builder
            .ins()
            .brif(ready, allocate, &[], merge, &absent);
        self.builder.switch_to_block(allocate);
        let size = self.builder.ins().iadd_imm_u(len, 8);
        let header = self.call(self.runtime.malloc, &[size])[0];
        self.builder.ins().brif(header, init, &[], merge, &absent);
        self.builder.switch_to_block(init);
        let one = self.builder.ins().iconst(PTR, 1);
        self.builder
            .ins()
            .store(MemFlagsData::new(), one, header, 0);
        let data = self.builder.ins().iadd_imm_u(header, 8);
        self.builder.ins().brif(len, copy, &[], present, &[]);
        self.builder.switch_to_block(copy);
        self.call(self.runtime.memcpy, &[data, bytes, len]);
        self.builder.ins().jump(present, &[]);
        self.builder.switch_to_block(present);
        let yes = self.builder.ins().iconst(types::I8, 1);
        self.builder
            .ins()
            .jump(merge, &[yes.into(), data.into(), len.into()]);
        self.builder.switch_to_block(merge);
        Ok(result)
    }

    fn array_push(
        &mut self,
        array: crate::ir::Buffer,
        value: &Expr,
        locals: &Locals,
    ) -> Result<Value, String> {
        let values = self.expr(value, locals)?;
        let bytes = value.ty.array_stride(8) as i64;
        let header = self.buffer_address(array, locals)?;
        let len = self.builder.ins().load(PTR, MemFlagsData::new(), header, 8);
        let cap = self
            .builder
            .ins()
            .load(PTR, MemFlagsData::new(), header, 16);
        let room = self.builder.ins().icmp(IntCC::UnsignedLessThan, len, cap);
        let check = self.builder.create_block();
        let grow = self.builder.create_block();
        let resized = self.builder.create_block();
        let append = self.builder.create_block();
        let abort = self.builder.create_block();
        let done = self.builder.create_block();
        let result = self.builder.append_block_param(done, types::I8);
        let no = self.builder.ins().iconst(types::I8, 0);
        let yes = self.builder.ins().iconst(types::I8, 1);
        self.builder.ins().brif(room, append, &[], check, &[]);
        self.builder.switch_to_block(check);
        let fits = self.builder.ins().icmp_imm_u(
            IntCC::UnsignedLessThanOrEqual,
            cap,
            i64::MAX / bytes / 2,
        );
        self.builder.ins().brif(fits, grow, &[], abort, &[]);
        self.builder.switch_to_block(grow);
        let one = self.builder.ins().iconst(PTR, 1);
        let empty = self.builder.ins().icmp_imm_u(IntCC::Equal, cap, 0);
        let twice = self.builder.ins().iadd(cap, cap);
        let next = self.builder.ins().select(empty, one, twice);
        let stride = self.builder.ins().iconst(PTR, bytes);
        let size = self.builder.ins().imul(next, stride);
        let old = self.builder.ins().load(PTR, MemFlagsData::new(), header, 0);
        let ptr = self.call(self.runtime.realloc, &[old, size])[0];
        self.builder.ins().brif(ptr, resized, &[], abort, &[]);
        self.builder.switch_to_block(abort);
        self.text_refs(value.ty, &values, false);
        self.builder.ins().jump(done, &[no.into()]);
        self.builder.switch_to_block(resized);
        self.builder
            .ins()
            .store(MemFlagsData::new(), ptr, header, 0);
        self.builder
            .ins()
            .store(MemFlagsData::new(), next, header, 16);
        self.builder.ins().jump(append, &[]);
        self.builder.switch_to_block(append);
        let base = self.builder.ins().load(PTR, MemFlagsData::new(), header, 0);
        let stride = self.builder.ins().iconst(PTR, bytes);
        let offset = self.builder.ins().imul(len, stride);
        let address = self.builder.ins().iadd(base, offset);
        for (part, value) in values.into_iter().enumerate() {
            self.builder
                .ins()
                .store(MemFlagsData::new(), value, address, part as i32 * 8);
        }
        let one = self.builder.ins().iconst(PTR, 1);
        let length = self.builder.ins().iadd(len, one);
        self.builder
            .ins()
            .store(MemFlagsData::new(), length, header, 8);
        self.builder.ins().jump(done, &[yes.into()]);
        self.builder.switch_to_block(done);
        Ok(result)
    }

    fn select_arm(
        &mut self,
        block: Block,
        expr: &Expr,
        merge: Block,
        locals: &Locals,
    ) -> Result<(), String> {
        self.builder.switch_to_block(block);
        let args: Vec<_> = self
            .expr(expr, locals)?
            .into_iter()
            .map(BlockArg::from)
            .collect();
        self.builder.ins().jump(merge, &args);
        Ok(())
    }

    fn zero(&mut self, ty: Type) -> Value {
        match ty {
            types::F32 => self.builder.ins().f32const(0.0),
            types::F64 => self.builder.ins().f64const(0.0),
            _ => self.builder.ins().iconst(ty, 0),
        }
    }

    fn binary(&mut self, op: Bin, ty: Ty, lhs: Value, rhs: Value) -> Result<Value, String> {
        if matches!(ty, Ty::F32 | Ty::F64) {
            let ins = self.builder.ins();
            return Ok(match op {
                Bin::Add => ins.fadd(lhs, rhs),
                Bin::Sub => ins.fsub(lhs, rhs),
                Bin::Mul => ins.fmul(lhs, rhs),
                Bin::Div => ins.fdiv(lhs, rhs),
                Bin::Eq => ins.fcmp(FloatCC::Equal, lhs, rhs),
                Bin::Ne => ins.fcmp(FloatCC::NotEqual, lhs, rhs),
                Bin::Lt => ins.fcmp(FloatCC::LessThan, lhs, rhs),
                Bin::Le => ins.fcmp(FloatCC::LessThanOrEqual, lhs, rhs),
                Bin::Gt => ins.fcmp(FloatCC::GreaterThan, lhs, rhs),
                Bin::Ge => ins.fcmp(FloatCC::GreaterThanOrEqual, lhs, rhs),
                _ => return Err("unsupported floating-point operator".into()),
            });
        }
        if !matches!(ty, Ty::Int { .. } | Ty::Bool) {
            return Err(format!("unsupported operand type {ty}"));
        }
        let signed = matches!(ty, Ty::Int { signed: true, .. });
        if matches!(op, Bin::Div | Bin::Rem) {
            return Ok(self.integer_division(op, ty, signed, lhs, rhs));
        }
        let ins = self.builder.ins();
        Ok(match op {
            Bin::Add => ins.iadd(lhs, rhs),
            Bin::Sub => ins.isub(lhs, rhs),
            Bin::Mul => ins.imul(lhs, rhs),
            Bin::Eq => ins.icmp(IntCC::Equal, lhs, rhs),
            Bin::Ne => ins.icmp(IntCC::NotEqual, lhs, rhs),
            Bin::Lt if signed => ins.icmp(IntCC::SignedLessThan, lhs, rhs),
            Bin::Le if signed => ins.icmp(IntCC::SignedLessThanOrEqual, lhs, rhs),
            Bin::Gt if signed => ins.icmp(IntCC::SignedGreaterThan, lhs, rhs),
            Bin::Ge if signed => ins.icmp(IntCC::SignedGreaterThanOrEqual, lhs, rhs),
            Bin::Lt => ins.icmp(IntCC::UnsignedLessThan, lhs, rhs),
            Bin::Le => ins.icmp(IntCC::UnsignedLessThanOrEqual, lhs, rhs),
            Bin::Gt => ins.icmp(IntCC::UnsignedGreaterThan, lhs, rhs),
            Bin::Ge => ins.icmp(IntCC::UnsignedGreaterThanOrEqual, lhs, rhs),
            Bin::BitAnd => ins.band(lhs, rhs),
            Bin::BitOr => ins.bor(lhs, rhs),
            Bin::BitXor => ins.bxor(lhs, rhs),
            Bin::Shl => ins.ishl(lhs, rhs),
            Bin::Shr if signed => ins.sshr(lhs, rhs),
            Bin::Shr => ins.ushr(lhs, rhs),
            _ => return Err("unsupported integer operator".into()),
        })
    }

    fn checked_arithmetic(
        &mut self,
        op: Bin,
        ty: Ty,
        lhs: Value,
        rhs: Value,
    ) -> Result<Vec<Value>, String> {
        if matches!(op, Bin::Div | Bin::Rem) {
            return self.checked_division(op, ty, lhs, rhs);
        }
        let Ty::Int { signed, .. } = ty else {
            return Err("checked arithmetic requires integer operands".into());
        };
        let payload_ty = abi_types(ty)?[0];
        let ins = self.builder.ins();
        let (value, overflow) = match (op, signed) {
            (Bin::Add, true) => ins.sadd_overflow(lhs, rhs),
            (Bin::Add, false) => ins.uadd_overflow(lhs, rhs),
            (Bin::Sub, true) => ins.ssub_overflow(lhs, rhs),
            (Bin::Sub, false) => ins.usub_overflow(lhs, rhs),
            (Bin::Mul, true) => ins.smul_overflow(lhs, rhs),
            (Bin::Mul, false) => ins.umul_overflow(lhs, rhs),
            _ => return Err("unsupported checked operator".into()),
        };
        let tag = self.builder.ins().icmp_imm_u(IntCC::Equal, overflow, 0);
        let zero = self.builder.ins().iconst(payload_ty, 0);
        let payload = self.builder.ins().select(tag, value, zero);
        Ok(vec![tag, payload])
    }

    fn checked_division(
        &mut self,
        op: Bin,
        ty: Ty,
        lhs: Value,
        rhs: Value,
    ) -> Result<Vec<Value>, String> {
        let Ty::Int { bits, signed } = ty else {
            return Err("checked division requires integer operands".into());
        };
        let payload_ty = abi_types(ty)?[0];
        let zero_divisor = self.builder.ins().icmp_imm_u(IntCC::Equal, rhs, 0);
        let invalid = if signed {
            // The language treats signed MIN / -1 and MIN % -1 as invalid at every width.
            let min = i64::MIN >> (64 - bits);
            let at_min = self.builder.ins().icmp_imm_s(IntCC::Equal, lhs, min);
            let minus_one = self.builder.ins().icmp_imm_s(IntCC::Equal, rhs, -1);
            let overflow = self.builder.ins().band(at_min, minus_one);
            self.builder.ins().bor(zero_divisor, overflow)
        } else {
            zero_divisor
        };
        let compute = self.builder.create_block();
        let merge = self.builder.create_block();
        let tag = self.builder.append_block_param(merge, types::I8);
        let payload = self.builder.append_block_param(merge, payload_ty);
        let none = self.builder.ins().iconst(types::I8, 0);
        let zero = self.builder.ins().iconst(payload_ty, 0);
        self.builder
            .ins()
            .brif(invalid, merge, &[none.into(), zero.into()], compute, &[]);

        self.builder.switch_to_block(compute);
        let quotient_or_remainder = self.integer_division(op, ty, signed, lhs, rhs);
        let some = self.builder.ins().iconst(types::I8, 1);
        self.builder
            .ins()
            .jump(merge, &[some.into(), quotient_or_remainder.into()]);

        self.builder.switch_to_block(merge);
        Ok(vec![tag, payload])
    }

    fn integer_division(&mut self, op: Bin, ty: Ty, signed: bool, lhs: Value, rhs: Value) -> Value {
        let original = match ty {
            Ty::Int { bits: 8, .. } => Some(types::I8),
            Ty::Int { bits: 16, .. } => Some(types::I16),
            _ => None,
        };
        let (lhs, rhs) = match (original, signed) {
            (Some(_), true) => (
                self.builder.ins().sextend(types::I32, lhs),
                self.builder.ins().sextend(types::I32, rhs),
            ),
            (Some(_), false) => (
                self.builder.ins().uextend(types::I32, lhs),
                self.builder.ins().uextend(types::I32, rhs),
            ),
            (None, _) => (lhs, rhs),
        };
        let ins = self.builder.ins();
        let value = match (op, signed) {
            (Bin::Div, true) => ins.sdiv(lhs, rhs),
            (Bin::Div, false) => ins.udiv(lhs, rhs),
            (_, true) => ins.srem(lhs, rhs),
            (_, false) => ins.urem(lhs, rhs),
        };
        match original {
            Some(ty) => self.builder.ins().ireduce(ty, value),
            None => value,
        }
    }

    fn call(&mut self, id: FuncId, args: &[Value]) -> Vec<Value> {
        let callee = self.module.declare_func_in_func(id, self.builder.func);
        let call = self.builder.ins().call(callee, args);
        self.builder.inst_results(call).to_vec()
    }

    fn address_of(&mut self, id: DataId) -> Value {
        let data = self.module.declare_data_in_func(id, self.builder.func);
        self.builder.ins().symbol_value(PTR, data)
    }

    fn text(&mut self, bytes: &[u8]) -> Result<(Value, Value), String> {
        let id = if let Some(&id) = self.data.get(bytes) {
            id
        } else {
            let id = self
                .module
                .declare_anonymous_data(false, false)
                .map_err(|err| err.to_string())?;
            let mut data = DataDescription::new();
            // Give the empty string a valid address without including a terminator in its length.
            data.define(if bytes.is_empty() {
                Box::new([0])
            } else {
                bytes.into()
            });
            self.module
                .define_data(id, &data)
                .map_err(|err| err.to_string())?;
            self.data.insert(bytes.to_vec(), id);
            id
        };
        let ptr = self.address_of(id);
        let len = self.builder.ins().iconst(PTR, bytes.len() as i64);
        Ok((ptr, len))
    }

    fn buffer_address(
        &mut self,
        buffer: crate::ir::Buffer,
        locals: &Locals,
    ) -> Result<Value, String> {
        if buffer.indirect {
            Ok(self.builder.use_var(locals[buffer.local][0]))
        } else {
            self.buffers[buffer.local].ok_or_else(|| "expected buffer slot".into())
        }
    }

    fn buffer(&mut self, size: u32) -> Value {
        let slot = self.builder.create_sized_stack_slot(StackSlotData::new(
            StackSlotKind::ExplicitSlot,
            size,
            0,
        ));
        self.builder.ins().stack_addr(PTR, slot, 0)
    }

    fn write(&mut self, ty: Ty, values: &[Value]) -> Result<(), String> {
        let (ptr, len) = match ty {
            Ty::Text => (values[0], values[1]),
            Ty::Bool => {
                let (true_ptr, true_len) = self.text(b"true")?;
                let (false_ptr, false_len) = self.text(b"false")?;
                (
                    self.builder.ins().select(values[0], true_ptr, false_ptr),
                    self.builder.ins().select(values[0], true_len, false_len),
                )
            }
            Ty::Int { signed, .. } => self.format_integer(values[0], ty, signed)?,
            Ty::F32 | Ty::F64 => {
                // A fixed-signature conversion avoids the SysV variadic register-count ABI.
                const CAPACITY: u32 = 64;
                let buffer = self.buffer(CAPACITY);
                let capacity = self.builder.ins().iconst(PTR, i64::from(CAPACITY));
                let (callee, format) = if ty == Ty::F32 {
                    (self.runtime.strfromf, &b"%.9g\0"[..])
                } else {
                    (self.runtime.strfromd, &b"%.17g\0"[..])
                };
                let (format, _) = self.text(format)?;
                let len = self.call(callee, &[buffer, capacity, format, values[0]])[0];
                let len = self.builder.ins().uextend(PTR, len);
                // strfrom* returns an int count before truncation, or a negative error.
                let fits = self
                    .builder
                    .ins()
                    .icmp(IntCC::UnsignedLessThan, len, capacity);
                let empty = self.builder.ins().iconst(PTR, 0);
                let len = self.builder.ins().select(fits, len, empty);
                (buffer, len)
            }
            Ty::Optional(_) => return Err("cannot print an optional value".into()),
            Ty::Void => return Err("cannot print a void value".into()),
            Ty::Bytes(_) | Ty::ByteRef { .. } => {
                return Err("cannot print a buffer directly".into());
            }
            Ty::Record { .. } => return Err("cannot print a structure directly".into()),
            Ty::Array { .. } => return Err("cannot print an array directly".into()),
        };
        self.fwrite_stdout(ptr, len);
        Ok(())
    }

    fn fwrite_stdout(&mut self, ptr: Value, len: Value) -> Value {
        let stdout_address = self.address_of(self.runtime.stdout);
        let stdout = self
            .builder
            .ins()
            .load(PTR, MemFlagsData::new(), stdout_address, 0);
        let byte = self.builder.ins().iconst(PTR, 1);
        self.call(self.runtime.fwrite, &[ptr, byte, len, stdout])[0]
    }

    fn format_integer(
        &mut self,
        value: Value,
        ty: Ty,
        signed: bool,
    ) -> Result<(Value, Value), String> {
        // Write digits backwards. Treat a negated signed minimum as an unsigned magnitude.
        let value = if abi_types(ty)?[0] == types::I64 {
            value
        } else if signed {
            self.builder.ins().sextend(types::I64, value)
        } else {
            self.builder.ins().uextend(types::I64, value)
        };
        let negative = if signed {
            self.builder
                .ins()
                .icmp_imm_s(IntCC::SignedLessThan, value, 0)
        } else {
            self.builder.ins().iconst(types::I8, 0)
        };
        let negated = self.builder.ins().ineg(value);
        let magnitude = self.builder.ins().select(negative, negated, value);
        let buffer = self.buffer(21);
        let end = self.builder.ins().iadd_imm_u(buffer, 21);
        let ten = self.builder.ins().iconst(types::I64, 10);

        let digits = self.builder.create_block();
        let digits_end = self.builder.create_block();
        let minus = self.builder.create_block();
        let done = self.builder.create_block();
        let remaining = self.builder.append_block_param(digits, types::I64);
        let cursor = self.builder.append_block_param(digits, PTR);
        let start = self.builder.append_block_param(done, PTR);
        self.builder
            .ins()
            .jump(digits, &[magnitude.into(), end.into()]);

        self.builder.switch_to_block(digits);
        let quotient = self.builder.ins().udiv(remaining, ten);
        let remainder = self.builder.ins().urem(remaining, ten);
        let digit = self.builder.ins().ireduce(types::I8, remainder);
        let digit = self.builder.ins().iadd_imm_u(digit, i64::from(b'0'));
        let previous = self.builder.ins().iadd_imm_s(cursor, -1);
        self.builder
            .ins()
            .store(MemFlagsData::new(), digit, previous, 0);
        self.builder.ins().brif(
            quotient,
            digits,
            &[quotient.into(), previous.into()],
            digits_end,
            &[],
        );

        self.builder.switch_to_block(digits_end);
        self.builder
            .ins()
            .brif(negative, minus, &[], done, &[previous.into()]);

        self.builder.switch_to_block(minus);
        let with_sign = self.builder.ins().iadd_imm_s(previous, -1);
        let sign = self.builder.ins().iconst(types::I8, i64::from(b'-'));
        self.builder
            .ins()
            .store(MemFlagsData::new(), sign, with_sign, 0);
        self.builder.ins().jump(done, &[with_sign.into()]);

        self.builder.switch_to_block(done);
        let len = self.builder.ins().isub(end, start);
        Ok((start, len))
    }
}
