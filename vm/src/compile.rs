//! Compiles the Stage 0 AST to bytecode for the stack-machine VM.
//!
//! Variable storage stays in named environments (see `eval::Env`) so the
//! semantics — scoping, shadowing, closures over globals, spawned tasks
//! reading script variables — are identical to the tree-walk interpreter.
//! The bytecode layer replaces expression evaluation, control flow, and
//! function frames with a flat instruction stream.

use serde::{Deserialize, Serialize};
use std::sync::Arc;

use lplang_compiler::ast::{self, AstNode, BinOp, Expr, Item, Pattern, Stmt, UnOp};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Const {
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
    Unit,
    Pattern(Arc<Pattern>),
    Closure {
        params: Arc<Vec<String>>,
        body: Arc<Expr>,
        is_block: bool,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Op {
    Const(u32),
    Load(u32),
    LoadSlot(u32),
    Store(u32),
    StoreSlot(u32),
    /// Assignment semantics: walks the scope chain like the tree-walk runtime.
    StoreAssign(u32),
    Pop,
    Dup,
    Bin(BinOp),
    Unary(UnOp),
    Jump(u32),
    JumpIfFalse(u32),
    JumpIfTrue(u32),
    CallUser(u32, u8),
    CallBuiltin(u32, u8),
    MakeEnum(u32, u32, u8),
    LoadEnum(u32, u32),
    MakeStruct(u32, Vec<u32>, u8),
    GetField(u32),
    GetIndex,
    SetIndex,
    /// Drops the value *under* the top of the stack: `[a, b] → [b]`.
    PopUnder,
    MakeList(u16),
    MakeTuple(u16),
    Try(u32),
    Match(u32),
    IterNew,
    MakeRange,
    IterNext(u32),
    SpawnUser(u32, u8),
    SpawnBuiltin(u32, u8),
    MakeClosure(u32),
    CallValue(u8),
    CallMethod(u32, u8),
    Await,
    Ret,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CompiledFn {
    pub name: String,
    pub params: Vec<String>,
    pub start: u32,
    /// Local variable slots for this function (params, lets, pattern binds).
    pub slots: std::collections::HashMap<String, u32>,
    pub n_slots: u32,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Compiled {
    pub code: Vec<Op>,
    pub constants: Vec<Const>,
    pub functions: Vec<CompiledFn>,
    /// Inherent methods as a flat list so it serializes to JSON cleanly.
    pub impl_methods: Vec<(String, String, usize)>,
}

#[derive(Debug)]
pub struct CompileError {
    pub message: String,
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CompileError: {}", self.message)
    }
}

impl std::error::Error for CompileError {}

fn cerr<T>(message: impl Into<String>) -> Result<T, CompileError> {
    Err(CompileError {
        message: message.into(),
    })
}

pub const BUILTIN_NAMES: [&str; 13] = [
    "println",
    "print",
    "assert",
    "len",
    "append",
    "sleep",
    "is_ok",
    "is_err",
    "is_some",
    "is_none",
    "unwrap",
    "unwrap_or",
    "unwrap_result_or",
];

struct FnCompiler<'a> {
    code: &'a mut Compiled,
    /// (continue sites, break sites, whether break must drop an iterator)
    loops: Vec<(Vec<u32>, Vec<u32>, bool)>,
    /// `Try` ops waiting for the shared failure `Ret` at the fn epilogue.
    try_fails: Vec<u32>,
    /// Local variable slots, allocated on first declaration.
    slots: std::collections::HashMap<String, u32>,
    next_slot: u32,
    /// Top-level script variables must live in the global environment,
    /// so spawned functions can see them; slots are not used there.
    is_top_level: bool,
}

impl<'a> FnCompiler<'a> {
    fn push_const(&mut self, constant: Const) -> u32 {
        self.code.constants.push(constant);
        (self.code.constants.len() - 1) as u32
    }

    fn slot_for(&mut self, name: &str) -> u32 {
        if let Some(slot) = self.slots.get(name) {
            return *slot;
        }
        let slot = self.next_slot;
        self.next_slot += 1;
        self.slots.insert(name.to_string(), slot);
        slot
    }

    fn emit(&mut self, op: Op) -> u32 {
        self.code.code.push(op);
        (self.code.code.len() - 1) as u32
    }

    fn here(&self) -> u32 {
        self.code.code.len() as u32
    }

    fn patch_jump(&mut self, at: u32) {
        let target = self.here();
        match &mut self.code.code[at as usize] {
            Op::Jump(slot)
            | Op::JumpIfFalse(slot)
            | Op::JumpIfTrue(slot)
            | Op::IterNext(slot)
            | Op::Try(slot) => *slot = target,
            _ => unreachable!("patch_jump on non-jump"),
        }
    }
}

pub fn compile_programs(programs: &[Vec<AstNode<Item>>]) -> Result<Compiled, CompileError> {
    // Collect every function first so bodies can call later declarations.
    // Internal names get a unique suffix when two modules declare the same
    // name; call resolution uses the first declaration, like a single env.
    let names: Vec<String> = programs
        .iter()
        .flat_map(|program| program.iter())
        .flat_map(|node| match &node.node {
            Item::Fn(function) => vec![function.name.clone()],
            Item::Impl(impl_item) => impl_item
                .items
                .iter()
                .filter_map(|kind| match kind {
                    ast::ImplItemKind::Fn(function)
                        if function.sig.params.first().map(|p| p.name.as_str()) == Some("self") =>
                    {
                        Some(format!(
                            "{}::{}",
                            type_path_name(&impl_item.for_ty),
                            function.name
                        ))
                    }
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        })
        .collect();

    let mut compiled = Compiled::default();
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for (position, name) in names.iter().enumerate() {
        let internal = match seen.get(name) {
            Some(_) => {
                seen.insert(name.clone(), position);
                format!("{name}#{position}")
            }
            None => {
                seen.insert(name.clone(), position);
                name.clone()
            }
        };
        compiled.functions.push(CompiledFn {
            name: internal,
            params: Vec::new(),
            start: 0,
            slots: std::collections::HashMap::new(),
            n_slots: 0,
        });
    }

    let mut bodies: Vec<&ast::FnItem> = Vec::new();
    for program in programs {
        for node in program {
            match &node.node {
                Item::Fn(function) => bodies.push(function),
                Item::Impl(impl_item) => {
                    for kind in &impl_item.items {
                        if let ast::ImplItemKind::Fn(function) = kind {
                            if function.sig.params.first().map(|p| p.name.as_str()) == Some("self")
                            {
                                bodies.push(function);
                            }
                        }
                    }
                }
                Item::Use(_) | Item::Struct(_) | Item::Enum(_) | Item::Trait(_) => {}
                other => {
                    let kind = match other {
                        Item::Trait(_) => "traits",
                        Item::Impl(_) => "impl blocks",
                        Item::Const(_) => "consts",
                        Item::TypeAlias(_) => "type aliases",
                        Item::Mod(_) => "modules",
                        Item::ExternBlock(_) => "extern blocks",
                        Item::ComptimeBlock(_) => "comptime blocks",
                        _ => "declarations",
                    };
                    return cerr(format!(
                        "top-level {kind} are not supported by the bytecode compiler yet"
                    ));
                }
            }
        }
    }

    // Bodies compile in declaration order, matching the `names` slots.
    for (body_index, function) in bodies.iter().enumerate() {
        let idx = body_index;
        compiled.functions[idx].start = compiled.code.len() as u32;
        compiled.functions[idx].params =
            function.sig.params.iter().map(|p| p.name.clone()).collect();
        let mut fc = FnCompiler {
            code: &mut compiled,
            loops: Vec::new(),
            try_fails: Vec::new(),
            slots: std::collections::HashMap::new(),
            next_slot: 0,
            is_top_level: function.name.starts_with("__top_level"),
        };
        for param in &function.sig.params {
            fc.slot_for(&param.name);
        }
        fc.compile_block(&function.body.stmts)?;
        let unit = fc.push_const(Const::Unit);
        fc.emit(Op::Const(unit));
        fc.emit(Op::Ret);
        // Shared failure return for every `?` in this function.
        if !fc.try_fails.is_empty() {
            let ret_ip = fc.emit(Op::Ret);
            for fail in fc.try_fails.drain(..) {
                if let Op::Try(target) = &mut fc.code.code[fail as usize] {
                    *target = ret_ip;
                }
            }
        }
        let FnCompiler {
            slots, next_slot, ..
        } = fc;
        compiled.functions[idx].slots = slots;
        compiled.functions[idx].n_slots = next_slot;
    }

    // Register inherent methods with their function slots.
    let mut method_index = 0;
    for program in programs {
        for node in program {
            if let Item::Impl(impl_item) = &node.node {
                let type_name = type_path_name(&impl_item.for_ty);
                for kind in &impl_item.items {
                    if let ast::ImplItemKind::Fn(function) = kind {
                        if function.sig.params.first().map(|p| p.name.as_str()) == Some("self") {
                            compiled.impl_methods.push((
                                type_name.clone(),
                                function.name.clone(),
                                method_index,
                            ));
                            method_index += 1;
                        }
                    }
                }
            }
        }
    }

    Ok(compiled)
}

fn type_path_name(ty: &ast::Type) -> String {
    match ty {
        ast::Type::Path(path) => path.segments.join("::"),
        ast::Type::Group(inner) => type_path_name(inner),
        _ => String::new(),
    }
}

impl<'a> FnCompiler<'a> {
    fn compile_block(&mut self, stmts: &[Stmt]) -> Result<(), CompileError> {
        for stmt in stmts {
            self.compile_stmt(stmt)?;
        }
        Ok(())
    }

    fn compile_stmt(&mut self, stmt: &Stmt) -> Result<(), CompileError> {
        match stmt {
            Stmt::Empty => {}
            Stmt::Item(_) => {
                return cerr("nested declarations are not supported by the bytecode compiler yet");
            }
            Stmt::Let { pattern, value, .. } => {
                self.compile_expr(value)?;
                self.compile_pattern_bind(pattern)?;
            }
            Stmt::Expr(expr) => match expr {
                Expr::While(cond, body) => {
                    let loop_ip = self.here();
                    self.loops.push((Vec::new(), Vec::new(), false));
                    self.compile_expr(cond)?;
                    let exit_jump = self.emit(Op::JumpIfFalse(0));
                    self.compile_block(&body.stmts)?;
                    self.finish_loop(loop_ip, exit_jump);
                }
                Expr::For(pattern, iterable, body) => {
                    self.compile_expr(iterable)?;
                    self.emit(Op::IterNew);
                    let loop_ip = self.here();
                    self.loops.push((Vec::new(), Vec::new(), true));
                    let iter_next = self.emit(Op::IterNext(0));
                    self.compile_pattern_bind(pattern)?;
                    self.compile_block(&body.stmts)?;
                    self.finish_loop(loop_ip, iter_next);
                }
                Expr::If(cond, then_body, else_body) => {
                    self.compile_expr(cond)?;
                    let else_jump = self.emit(Op::JumpIfFalse(0));
                    self.compile_block(&then_body.stmts)?;
                    match else_body {
                        Some(else_body) => {
                            let end_jump = self.emit(Op::Jump(0));
                            self.patch_jump(else_jump);
                            self.compile_block(&else_body.stmts)?;
                            self.patch_jump(end_jump);
                        }
                        None => self.patch_jump(else_jump),
                    }
                    let unit = self.push_const(Const::Unit);
                    self.emit(Op::Const(unit));
                }
                Expr::Return(value) => {
                    match value {
                        Some(inner) => self.compile_expr(inner)?,
                        None => {
                            let unit = self.push_const(Const::Unit);
                            self.emit(Op::Const(unit));
                        }
                    }
                    self.emit(Op::Ret);
                }
                Expr::Break(_) => {
                    let drop_iter = self
                        .loops
                        .last()
                        .expect("break outside loop is rejected earlier")
                        .2;
                    if drop_iter {
                        self.emit(Op::Pop);
                    }
                    let jump = self.emit(Op::Jump(0));
                    self.loops
                        .last_mut()
                        .expect("break outside loop is rejected earlier")
                        .1
                        .push(jump);
                }
                Expr::Continue => {
                    let jump = self.emit(Op::Jump(0));
                    self.loops
                        .last_mut()
                        .expect("continue outside loop is rejected earlier")
                        .0
                        .push(jump);
                }
                other => {
                    self.compile_expr(other)?;
                    self.emit(Op::Pop);
                }
            },
        }
        Ok(())
    }

    /// Patches continue/break sites after a loop body and closes the loop.
    fn finish_loop(&mut self, loop_ip: u32, exit_jump: u32) {
        self.emit(Op::Jump(loop_ip));
        let (continues, breaks, _) = self.loops.pop().expect("loop stack");
        for at in continues {
            if let Op::Jump(target) = &mut self.code.code[at as usize] {
                *target = loop_ip;
            }
        }
        for at in breaks {
            self.patch_jump(at);
        }
        self.patch_jump(exit_jump);
    }

    /// Compiles a pattern binding: the value is on top of the stack.
    fn compile_pattern_bind(&mut self, pattern: &Pattern) -> Result<(), CompileError> {
        match pattern {
            Pattern::Var(name) => {
                if self.is_top_level {
                    let name_c = self.push_const(Const::Str(name.clone()));
                    self.emit(Op::Store(name_c));
                } else {
                    let slot = self.slot_for(name);
                    self.emit(Op::StoreSlot(slot));
                }
                Ok(())
            }
            Pattern::Wildcard => {
                self.emit(Op::Pop);
                Ok(())
            }
            Pattern::Binding { name, pattern } => {
                self.emit(Op::Dup);
                if self.is_top_level {
                    let name_c = self.push_const(Const::Str(name.clone()));
                    self.emit(Op::Store(name_c));
                } else {
                    let slot = self.slot_for(name);
                    self.emit(Op::StoreSlot(slot));
                }
                self.compile_pattern_bind(pattern)
            }
            Pattern::Tuple(patterns) => {
                for (index, inner) in patterns.iter().enumerate() {
                    self.emit(Op::Dup);
                    let index_c = self.push_const(Const::Int(index as i64));
                    self.emit(Op::Const(index_c));
                    self.emit(Op::GetIndex);
                    self.compile_pattern_bind(inner)?;
                }
                self.emit(Op::Pop);
                Ok(())
            }
            _ => cerr("this pattern is not supported by the bytecode compiler yet"),
        }
    }

    fn compile_expr(&mut self, expr: &Expr) -> Result<(), CompileError> {
        match expr {
            Expr::Literal(literal) => {
                let constant = match literal {
                    ast::Literal::Int(n) => Const::Int(*n),
                    ast::Literal::Float(f) => Const::Float(*f),
                    ast::Literal::Str(text) => Const::Str(text.clone()),
                    ast::Literal::Char(c) => Const::Str(c.to_string()),
                    ast::Literal::Bool(b) => Const::Bool(*b),
                    ast::Literal::Underscore => Const::Unit,
                };
                let c = self.push_const(constant);
                self.emit(Op::Const(c));
            }
            Expr::Var(name) => {
                if let Some((enum_name, variant)) = name.split_once("::") {
                    let type_c = self.push_const(Const::Str(enum_name.to_string()));
                    let variant_c = self.push_const(Const::Str(variant.to_string()));
                    self.emit(Op::LoadEnum(type_c, variant_c));
                } else if !self.is_top_level && self.slots.contains_key(name) {
                    let slot = self.slots[name];
                    self.emit(Op::LoadSlot(slot));
                } else {
                    let name_c = self.push_const(Const::Str(name.clone()));
                    self.emit(Op::Load(name_c));
                }
            }
            Expr::TupleLit(elements) => {
                for element in elements {
                    self.compile_expr(element)?;
                }
                self.emit(Op::MakeTuple(elements.len() as u16));
            }
            Expr::ArrayLit(elements) => {
                for element in elements {
                    self.compile_expr(element)?;
                }
                self.emit(Op::MakeList(elements.len() as u16));
            }
            Expr::StructLit { path, fields } => {
                let name_c = self.push_const(Const::Str(path.segments.join("::")));
                let field_names: Vec<u32> = fields
                    .iter()
                    .map(|f| self.push_const(Const::Str(f.name.clone())))
                    .collect();
                for field in fields {
                    self.compile_expr(&field.value)?;
                }
                self.emit(Op::MakeStruct(name_c, field_names, fields.len() as u8));
            }
            Expr::Field(base, name) => {
                self.compile_expr(base)?;
                let name_c = self.push_const(Const::Str(name.clone()));
                self.emit(Op::GetField(name_c));
            }
            Expr::Index(base, index) => {
                self.compile_expr(base)?;
                self.compile_expr(index)?;
                self.emit(Op::GetIndex);
            }
            Expr::Binary(op, left, right) => match op {
                BinOp::And => {
                    // left; if !left -> end (left is the result); right
                    self.compile_expr(left)?;
                    self.emit(Op::Dup);
                    let short = self.emit(Op::JumpIfFalse(0));
                    self.emit(Op::Pop);
                    self.compile_expr(right)?;
                    self.patch_jump(short);
                }
                BinOp::Or => {
                    self.compile_expr(left)?;
                    self.emit(Op::Dup);
                    let short = self.emit(Op::JumpIfTrue(0));
                    self.emit(Op::Pop);
                    self.compile_expr(right)?;
                    self.patch_jump(short);
                }
                other => {
                    self.compile_expr(left)?;
                    self.compile_expr(right)?;
                    self.emit(Op::Bin(*other));
                }
            },
            Expr::Unary(op, operand) => {
                self.compile_expr(operand)?;
                self.emit(Op::Unary(*op));
            }
            Expr::Assign(target, value) => {
                match target.as_ref() {
                    Expr::Var(name) => {
                        self.compile_expr(value)?;
                        if self.is_top_level {
                            let name_c = self.push_const(Const::Str(name.clone()));
                            self.emit(Op::StoreAssign(name_c));
                        } else if let Some(slot) = self.slots.get(name).copied() {
                            self.emit(Op::StoreSlot(slot));
                        } else {
                            let name_c = self.push_const(Const::Str(name.clone()));
                            self.emit(Op::StoreAssign(name_c));
                        }
                    }
                    Expr::Index(base, index) => {
                        self.compile_expr(base)?;
                        self.compile_expr(index)?;
                        self.compile_expr(value)?;
                        self.emit(Op::SetIndex);
                    }
                    _ => {
                        return cerr(
                            "this assignment target is not supported by the bytecode compiler yet",
                        );
                    }
                }
                let unit = self.push_const(Const::Unit);
                self.emit(Op::Const(unit));
            }
            Expr::Try(operand) => {
                self.compile_expr(operand)?;
                let fail = self.emit(Op::Try(0));
                self.try_fails.push(fail);
            }
            Expr::Match(scrutinee, arms) => {
                self.compile_expr(scrutinee)?;
                let mut end_patches = Vec::new();
                for arm in arms {
                    let pattern_c = self.push_const(Const::Pattern(Arc::new(arm.pattern.clone())));
                    self.emit(Op::Dup); // Match consumes one scrutinee copy
                    self.emit(Op::Match(pattern_c));
                    let next_arm = self.emit(Op::JumpIfFalse(0));
                    let guard_failed = if let Some(guard) = &arm.guard {
                        self.compile_expr(guard)?;
                        Some(self.emit(Op::JumpIfFalse(0)))
                    } else {
                        None
                    };
                    self.compile_expr(&arm.body)?;
                    self.emit(Op::PopUnder); // drop the scrutinee, keep the result
                    end_patches.push(self.emit(Op::Jump(0)));
                    self.patch_jump(next_arm);
                    if let Some(guard_failed) = guard_failed {
                        self.patch_jump(guard_failed);
                    }
                }
                self.emit(Op::Pop); // scrutinee with no matching arm
                let unit = self.push_const(Const::Unit);
                self.emit(Op::Const(unit));
                let here = self.here();
                for at in end_patches {
                    if let Op::Jump(target) = &mut self.code.code[at as usize] {
                        *target = here;
                    }
                }
            }
            Expr::Closure { params, body, .. } => {
                let param_names: Vec<String> = params.iter().map(|p| p.name.clone()).collect();
                let is_block = matches!(body.as_ref(), Expr::Block(_));
                let c = self.push_const(Const::Closure {
                    params: Arc::new(param_names),
                    body: Arc::new(*body.clone()),
                    is_block,
                });
                self.emit(Op::MakeClosure(c));
            }
            Expr::Block(block) => {
                self.compile_block(&block.stmts)?;
                let unit = self.push_const(Const::Unit);
                self.emit(Op::Const(unit));
            }
            Expr::Call(callee, args) => {
                self.compile_call(callee, args, false)?;
            }
            Expr::MethodCall(base, name, args) => {
                self.compile_expr(base)?;
                for arg in args {
                    self.compile_expr(arg)?;
                }
                let name_c = self.push_const(Const::Str(name.clone()));
                self.emit(Op::CallMethod(name_c, args.len() as u8));
            }
            Expr::Spawn(operand) => {
                if let Expr::Call(callee, args) = operand.as_ref() {
                    self.compile_call(callee, args, true)?;
                } else {
                    self.compile_expr(operand)?;
                    self.emit(Op::Await);
                }
            }
            Expr::Await(operand) => {
                self.compile_expr(operand)?;
                self.emit(Op::Await);
            }
            Expr::Range(start, end) => {
                self.compile_expr(start)?;
                self.compile_expr(end)?;
                self.emit(Op::MakeRange);
            }
            other => {
                return cerr(format!(
                    "{other:?} is not supported by the bytecode compiler yet"
                ));
            }
        }
        Ok(())
    }

    fn compile_call(
        &mut self,
        callee: &Expr,
        args: &[Expr],
        spawn: bool,
    ) -> Result<(), CompileError> {
        let name = match callee {
            Expr::Var(name) => name.clone(),
            _ => return cerr("only named calls are supported by the bytecode compiler yet"),
        };

        if let Some((enum_name, variant)) = name.split_once("::") {
            let type_c = self.push_const(Const::Str(enum_name.to_string()));
            let variant_c = self.push_const(Const::Str(variant.to_string()));
            for arg in args {
                self.compile_expr(arg)?;
            }
            self.emit(Op::MakeEnum(type_c, variant_c, args.len() as u8));
            return Ok(());
        }

        for arg in args {
            self.compile_expr(arg)?;
        }

        let name_c = self.push_const(Const::Str(name.clone()));
        let argc = args.len() as u8;
        if BUILTIN_NAMES.contains(&name.as_str()) {
            self.emit(if spawn {
                Op::SpawnBuiltin(name_c, argc)
            } else {
                Op::CallBuiltin(name_c, argc)
            });
            return Ok(());
        }

        if let Some(fn_idx) = self.code.functions.iter().position(|f| f.name == name) {
            self.emit(if spawn {
                Op::SpawnUser(fn_idx as u32, argc)
            } else {
                Op::CallUser(fn_idx as u32, argc)
            });
            return Ok(());
        }

        // The callee may be a closure stored in a variable.
        if !self.is_top_level && self.slots.contains_key(&name) {
            let slot = self.slots[&name];
            self.emit(Op::LoadSlot(slot));
        } else {
            self.emit(Op::Load(name_c));
        }
        self.emit(Op::CallValue(argc));
        Ok(())
    }
}

impl Compiled {
    /// Serializes compiled bytecode to a pretty-printed `.lpbc` JSON document.
    pub fn to_json(&self) -> Result<String, CompileError> {
        serde_json::to_string_pretty(self).map_err(|err| CompileError {
            message: err.to_string(),
        })
    }

    /// Loads bytecode previously written by `to_json`.
    pub fn from_json(text: &str) -> Result<Compiled, CompileError> {
        serde_json::from_str(text).map_err(|err| CompileError {
            message: err.to_string(),
        })
    }
}
