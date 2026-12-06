//! Stack-machine VM executing the bytecode from `compile.rs`.
//!
//! Reuses the tree-walk runtime's values, environments, pattern matcher, and
//! builtin dispatch, so behavior is identical; only evaluation and frames are
//! bytecode-driven.

use std::sync::{Arc, Mutex};

use anyhow::Result;

use crate::compile::{Compiled, Const, Op};
use crate::eval::{
    self, Env, EnvInner, EvalResult, Value, VmError, apply_binary, dispatch_builtin, env_assign,
    env_define, env_lookup, field_get, index_get, index_set, make_iter, match_pattern,
};

const MAX_FRAMES: usize = 1000;

pub struct Vm {
    code: Arc<Compiled>,
    globals: Env,
}

impl Vm {
    pub fn new(compiled: Compiled) -> Self {
        let globals: Env = Arc::new(Mutex::new(EnvInner::default()));
        for name in crate::compile::BUILTIN_NAMES {
            env_define(&globals, name, Value::Builtin(name));
        }
        Self {
            code: Arc::new(compiled),
            globals,
        }
    }

    /// Runs every top-level script function in declaration order.
    pub fn run(&mut self) -> Result<(), VmError> {
        let entries: Vec<usize> = self
            .code
            .functions
            .iter()
            .enumerate()
            .filter(|(_, f)| f.name.starts_with("__top_level"))
            .map(|(idx, _)| idx)
            .collect();
        for idx in entries {
            self.run_fn(idx, Vec::new(), 0)?;
        }
        Ok(())
    }

    fn const_value(&self, index: u32) -> Value {
        match &self.code.constants[index as usize] {
            Const::Int(n) => Value::Int(*n),
            Const::Float(f) => Value::Float(*f),
            Const::Str(text) => Value::Str(text.clone()),
            Const::Bool(b) => Value::Bool(*b),
            Const::Unit | Const::Pattern(_) | Const::Closure { .. } => Value::Unit,
        }
    }

    fn name_of(&self, index: u32) -> &str {
        match &self.code.constants[index as usize] {
            Const::Str(text) => text,
            _ => panic!("constant {} is not a name", index),
        }
    }

    fn run_fn(&self, fn_index: usize, args: Vec<Value>, depth: usize) -> EvalResult {
        let function = &self.code.functions[fn_index];
        if args.len() != function.params.len() {
            return Err(VmError::Runtime(format!(
                "{}() expects {} argument(s), got {}",
                function.name,
                function.params.len(),
                args.len()
            )));
        }
        // Top-level script functions run directly in the global environment
        // (like the Python runtime) so spawned functions can read script
        // variables.
        let env = if function.name.starts_with("__top_level") {
            self.globals.clone()
        } else {
            EnvInner::new_child(self.globals.clone())
        };
        let mut locals = vec![Value::Unit; function.n_slots as usize];
        for (param, value) in function.params.iter().zip(args) {
            if let Some(slot) = function.slots.get(param) {
                locals[*slot as usize] = value;
            } else {
                env_define(&env, param, value);
            }
        }

        let mut stack: Vec<Value> = Vec::new();
        let mut ip = function.start as usize;

        if depth > MAX_FRAMES {
            return Err(VmError::Runtime("maximum recursion depth exceeded".into()));
        }
        loop {
            let op = &self.code.code[ip];
            if std::env::var_os("LPLANG_TRACE").is_some() {
                eprintln!("ip={} op={:?} stack={}", ip, op, stack.len());
            }
            ip += 1;
            match op {
                Op::Const(index) => stack.push(self.const_value(*index)),
                Op::LoadSlot(slot) => {
                    let value = locals.get(*slot as usize).cloned().unwrap_or(Value::Unit);
                    stack.push(value);
                }
                Op::Load(name) => {
                    let name = self.name_of(*name);
                    match env_lookup(&env, name) {
                        Some(value) => stack.push(value),
                        None => {
                            return Err(VmError::Runtime(format!("undefined variable '{name}'")));
                        }
                    }
                }
                Op::StoreSlot(slot) => {
                    let value = stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                    locals[*slot as usize] = value;
                }
                Op::Store(name) => {
                    let value = stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                    let name = self.name_of(*name);
                    env_define(&env, name, value);
                }
                Op::StoreAssign(name) => {
                    let value = stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                    let name = self.name_of(*name);
                    env_assign(&env, name, value)?;
                }
                Op::Pop => {
                    stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                }
                Op::Dup => {
                    let top = stack
                        .last()
                        .ok_or_else(|| {
                            VmError::Runtime("stack underflow in the bytecode VM".into())
                        })?
                        .clone();
                    stack.push(top);
                }
                Op::PopUnder => {
                    let top = stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                    stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                    stack.push(top);
                }
                Op::Bin(op) => {
                    let right = stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                    let left = stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                    stack.push(apply_binary(*op, left, right)?);
                }
                Op::Unary(op) => {
                    let operand = stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                    stack.push(match op {
                        lplang_compiler::ast::UnOp::Neg => match operand {
                            Value::Int(n) => n.checked_neg().map(Value::Int).ok_or_else(|| {
                                VmError::Runtime("integer overflow in negation".into())
                            })?,
                            Value::Float(f) => Value::Float(-f),
                            other => {
                                return Err(VmError::Runtime(format!(
                                    "unary '-' requires a number, got {}",
                                    eval::display(&other)
                                )));
                            }
                        },
                        lplang_compiler::ast::UnOp::Not => match operand {
                            Value::Bool(b) => Value::Bool(!b),
                            other => {
                                return Err(VmError::Runtime(format!(
                                    "operator '!' requires a bool operand, got {}",
                                    eval::display(&other)
                                )));
                            }
                        },
                        other => {
                            return Err(VmError::Runtime(format!(
                                "operator {other:?} is not supported by the bytecode VM"
                            )));
                        }
                    });
                }
                Op::Jump(target) => ip = *target as usize,
                Op::JumpIfFalse(target) => match stack
                    .pop()
                    .ok_or_else(|| VmError::Runtime("stack underflow in the bytecode VM".into()))?
                {
                    Value::Bool(false) => ip = *target as usize,
                    Value::Bool(true) => {}
                    other => {
                        return Err(VmError::Runtime(format!(
                            "condition must be a bool, got {}",
                            eval::display(&other)
                        )));
                    }
                },
                Op::JumpIfTrue(target) => match stack
                    .pop()
                    .ok_or_else(|| VmError::Runtime("stack underflow in the bytecode VM".into()))?
                {
                    Value::Bool(true) => ip = *target as usize,
                    Value::Bool(false) => {}
                    other => {
                        return Err(VmError::Runtime(format!(
                            "condition must be a bool, got {}",
                            eval::display(&other)
                        )));
                    }
                },
                Op::CallUser(fn_index, argc) => {
                    let mut args = Vec::with_capacity(*argc as usize);
                    for _ in 0..*argc {
                        args.push(stack.pop().ok_or_else(|| {
                            VmError::Runtime("stack underflow in the bytecode VM".into())
                        })?);
                    }
                    args.reverse();
                    let result = self.run_fn(*fn_index as usize, args, depth + 1)?;
                    stack.push(result);
                }
                Op::MakeClosure(index) => {
                    // Materialize slot values into the captured environment so
                    // closures defined inside functions see their locals.
                    for (name, slot) in &function.slots {
                        env_define(&env, name, locals[*slot as usize].clone());
                    }
                    let (params, body, is_block) = match &self.code.constants[*index as usize] {
                        Const::Closure {
                            params,
                            body,
                            is_block,
                        } => (params.clone(), body.clone(), *is_block),
                        _ => panic!("MakeClosure operand must be a closure constant"),
                    };
                    let body_stmts: Vec<lplang_compiler::ast::Stmt> = if is_block {
                        match body.as_ref() {
                            lplang_compiler::ast::Expr::Block(block) => block.stmts.clone(),
                            other => vec![lplang_compiler::ast::Stmt::Expr(other.clone())],
                        }
                    } else {
                        vec![lplang_compiler::ast::Stmt::Expr(
                            lplang_compiler::ast::Expr::Return(Some(Box::new((*body).clone()))),
                        )]
                    };
                    stack.push(Value::Fn(Arc::new(eval::LpFn {
                        name: "<closure>".to_string(),
                        params: (*params).clone(),
                        body: body_stmts,
                        env: env.clone(),
                    })));
                }
                Op::CallValue(argc) => {
                    // The callee is pushed after its arguments, so it is on top.
                    let callee = stack.pop().expect("stack underflow");
                    let mut args = Vec::with_capacity(*argc as usize);
                    for _ in 0..*argc {
                        args.push(stack.pop().expect("stack underflow"));
                    }
                    args.reverse();
                    let result = match callee {
                        Value::Fn(lp_fn) => eval::Interpreter::new().call_function(&lp_fn, args)?,
                        Value::Builtin(name) => dispatch_builtin(name, args)?,
                        Value::Enum(instance) if instance.args.is_empty() => {
                            Value::Enum(Arc::new(eval::EnumInst {
                                type_name: instance.type_name.clone(),
                                variant: instance.variant.clone(),
                                args,
                            }))
                        }
                        other => {
                            return Err(VmError::Runtime(format!(
                                "{} is not callable",
                                eval::display(&other)
                            )));
                        }
                    };
                    stack.push(result);
                }
                Op::CallMethod(name, argc) => {
                    let mut args = Vec::with_capacity(*argc as usize);
                    for _ in 0..*argc {
                        args.push(stack.pop().expect("stack underflow"));
                    }
                    args.reverse();
                    let target = stack.pop().expect("stack underflow");
                    if let Value::Struct(instance) = &target {
                        let type_name = instance.lock().expect("value lock").type_name.clone();
                        let key = (type_name, self.name_of(*name).to_string());
                        if let Some((_, _, fn_index)) = self
                            .code
                            .impl_methods
                            .iter()
                            .find(|(ty, method, _)| *ty == key.0 && *method == key.1)
                        {
                            let mut call_args = vec![target.clone()];
                            call_args.extend(args);
                            let result = self.run_fn(*fn_index, call_args, depth + 1)?;
                            stack.push(result);
                            continue;
                        }
                    }
                    stack.push(eval::dispatch_method(&target, self.name_of(*name), args)?);
                }
                Op::CallBuiltin(name, argc) => {
                    let mut args = Vec::with_capacity(*argc as usize);
                    for _ in 0..*argc {
                        args.push(stack.pop().ok_or_else(|| {
                            VmError::Runtime("stack underflow in the bytecode VM".into())
                        })?);
                    }
                    args.reverse();
                    stack.push(dispatch_builtin(self.name_of(*name), args)?);
                }
                Op::MakeEnum(type_name, variant, argc) => {
                    let mut values = Vec::with_capacity(*argc as usize);
                    for _ in 0..*argc {
                        values.push(stack.pop().ok_or_else(|| {
                            VmError::Runtime("stack underflow in the bytecode VM".into())
                        })?);
                    }
                    values.reverse();
                    stack.push(Value::Enum(Arc::new(eval::EnumInst {
                        type_name: self.name_of(*type_name).to_string(),
                        variant: self.name_of(*variant).to_string(),
                        args: values,
                    })));
                }
                Op::LoadEnum(type_name, variant) => {
                    stack.push(Value::Enum(Arc::new(eval::EnumInst {
                        type_name: self.name_of(*type_name).to_string(),
                        variant: self.name_of(*variant).to_string(),
                        args: Vec::new(),
                    })));
                }
                Op::MakeStruct(type_name, field_names, argc) => {
                    let mut values = Vec::with_capacity(*argc as usize);
                    for _ in 0..*argc {
                        values.push(stack.pop().ok_or_else(|| {
                            VmError::Runtime("stack underflow in the bytecode VM".into())
                        })?);
                    }
                    values.reverse();
                    let fields = field_names
                        .iter()
                        .zip(values)
                        .map(|(name, value)| (self.name_of(*name).to_string(), value))
                        .collect();
                    stack.push(Value::Struct(Arc::new(Mutex::new(eval::StructInst {
                        type_name: self.name_of(*type_name).to_string(),
                        fields,
                    }))));
                }
                Op::GetField(name) => {
                    let object = stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                    stack.push(field_get(&object, self.name_of(*name))?);
                }
                Op::GetIndex => {
                    let index = stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                    let base = stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                    stack.push(index_get(&base, &index)?);
                }
                Op::SetIndex => {
                    let value = stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                    let index = stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                    let base = stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                    index_set(&base, &index, value)?;
                    stack.push(Value::Unit);
                }
                Op::MakeList(count) => {
                    let mut items = Vec::with_capacity(*count as usize);
                    for _ in 0..*count {
                        items.push(stack.pop().ok_or_else(|| {
                            VmError::Runtime("stack underflow in the bytecode VM".into())
                        })?);
                    }
                    items.reverse();
                    stack.push(Value::List(Arc::new(Mutex::new(items))));
                }
                Op::MakeTuple(count) => {
                    let mut items = Vec::with_capacity(*count as usize);
                    for _ in 0..*count {
                        items.push(stack.pop().ok_or_else(|| {
                            VmError::Runtime("stack underflow in the bytecode VM".into())
                        })?);
                    }
                    items.reverse();
                    stack.push(Value::Tuple(items));
                }
                Op::Try(fail_ip) => {
                    let operand = stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                    match &operand {
                        Value::Enum(instance)
                            if instance.variant == "Ok" || instance.variant == "Some" =>
                        {
                            if instance.args.len() != 1 {
                                return Err(VmError::Runtime(format!(
                                    "{}::{} must carry exactly one value",
                                    instance.type_name, instance.variant
                                )));
                            }
                            stack.push(instance.args[0].clone());
                        }
                        Value::Enum(instance)
                            if instance.variant == "Err" || instance.variant == "None" =>
                        {
                            // Propagate the whole value, like the tree-walk runtime.
                            stack.push(operand);
                            ip = *fail_ip as usize;
                        }
                        _ => {
                            return Err(VmError::Runtime(
                                "operator '?' can only be used on Result or Option".into(),
                            ));
                        }
                    }
                }
                Op::Match(pattern_index) => {
                    let scrutinee = stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                    let pattern = match &self.code.constants[*pattern_index as usize] {
                        Const::Pattern(pattern) => pattern.clone(),
                        _ => panic!("Match operand must be a pattern constant"),
                    };
                    let mut bindings = Vec::new();
                    let matched = match_pattern(&pattern, &scrutinee, &mut bindings);
                    if std::env::var_os("LPLANG_TRACE").is_some() {
                        eprintln!(
                            "match pattern={:?} scrut={} -> {matched}",
                            pattern,
                            eval::display(&scrutinee)
                        );
                    }
                    if matched {
                        for (name, value) in bindings {
                            if let Some(slot) = function.slots.get(&name) {
                                locals[*slot as usize] = value;
                            } else {
                                env_define(&env, &name, value);
                            }
                        }
                        stack.push(Value::Bool(true));
                    } else {
                        stack.push(Value::Bool(false));
                    }
                }
                Op::MakeRange => {
                    let end = stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                    let start = stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                    match (start, end) {
                        (Value::Int(a), Value::Int(b)) => stack.push(Value::Range(a, b)),
                        _ => return Err(VmError::Runtime("range bounds must be ints".into())),
                    }
                }
                Op::IterNew => {
                    let iterable = stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                    stack.push(make_iter(&iterable)?);
                }
                Op::IterNext(done_ip) => {
                    let iterator = stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                    let next = match &iterator {
                        Value::Iter(state) => state.lock().expect("value lock").next(),
                        _ => {
                            return Err(VmError::Runtime(
                                "for-in requires a range, list, tuple, or string".into(),
                            ));
                        }
                    };
                    match next {
                        Some(value) => {
                            stack.push(iterator);
                            stack.push(value);
                        }
                        None => ip = *done_ip as usize,
                    }
                }
                Op::SpawnUser(fn_index, argc) => {
                    let mut args = Vec::with_capacity(*argc as usize);
                    for _ in 0..*argc {
                        args.push(stack.pop().ok_or_else(|| {
                            VmError::Runtime("stack underflow in the bytecode VM".into())
                        })?);
                    }
                    args.reverse();
                    stack.push(self.spawn_user(*fn_index as usize, args)?);
                }
                Op::SpawnBuiltin(name, argc) => {
                    let mut args = Vec::with_capacity(*argc as usize);
                    for _ in 0..*argc {
                        args.push(stack.pop().ok_or_else(|| {
                            VmError::Runtime("stack underflow in the bytecode VM".into())
                        })?);
                    }
                    args.reverse();
                    let name = self.name_of(*name).to_string();
                    let handle = eval::TaskHandle::new();
                    let thread_handle = handle.clone();
                    std::thread::spawn(move || {
                        let outcome = dispatch_builtin(&name, args);
                        thread_handle.finish(outcome);
                    });
                    stack.push(Value::Handle(handle));
                }
                Op::Await => {
                    let value = stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                    match value {
                        Value::Handle(handle) => stack.push(handle.wait()?),
                        other => stack.push(other),
                    }
                }
                Op::Ret => {
                    let value = stack.pop().ok_or_else(|| {
                        VmError::Runtime("stack underflow in the bytecode VM".into())
                    })?;
                    return Ok(value);
                }
            }
        }
    }

    fn spawn_user(&self, fn_index: usize, args: Vec<Value>) -> EvalResult {
        let expected = &self.code.functions[fn_index].params;
        if args.len() != expected.len() {
            return Err(VmError::Runtime(format!(
                "{}() expects {} argument(s), got {}",
                self.code.functions[fn_index].name,
                expected.len(),
                args.len()
            )));
        }
        let handle = eval::TaskHandle::new();
        let thread_handle = handle.clone();
        let code = self.code.clone();
        let globals = self.globals.clone();
        std::thread::spawn(move || {
            let task = Vm { code, globals };
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                task.run_fn(fn_index, args, 0)
            }))
            .unwrap_or_else(|payload| {
                Err(VmError::Runtime(format!(
                    "task panicked: {}",
                    eval::panic_message(payload)
                )))
            });
            thread_handle.finish(outcome);
        });
        Ok(Value::Handle(handle))
    }
}

impl Vm {
    /// Loads a `.lp` file, compiles it, and executes it on the bytecode VM.
    pub fn run_path(path: &std::path::Path) -> Result<()> {
        let modules = crate::loader::load_programs(path)?;
        let programs: Vec<Vec<lplang_compiler::ast::AstNode<lplang_compiler::ast::Item>>> =
            modules.into_iter().map(|module| module.items).collect();
        let compiled = crate::compile::compile_programs(&programs)
            .map_err(|err| anyhow::anyhow!(err.to_string()))?;
        Vm::new(compiled)
            .run()
            .map_err(|err| anyhow::anyhow!(err.to_string()))
    }
}

/// Loads a `.lp` file (with imports), compiles it, and runs it.
pub fn run_path(path: &std::path::Path) -> Result<()> {
    Vm::run_path(path)
}
