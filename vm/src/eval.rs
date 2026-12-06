//! Tree-walk interpreter for the Stage 0 AST.
//!
//! This is the Rust counterpart of `compiler/interpreter.py`. It executes the
//! parsed items directly instead of lowering to bytecode first. Semantics
//! mirror the Python Stage 0 runtime, including inclusive ranges and integer
//! division that truncates toward negative infinity.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Condvar, Mutex};

use lplang_compiler::ast::{self, AstNode, BinOp, Expr, Item, Pattern, Stmt, UnOp};

/// A runtime failure. `Escape` carries control flow out of expression
/// evaluation so `return`, `break`, and `continue` work inside nested
/// expressions such as `match` arms.
#[derive(Debug)]
pub enum VmError {
    Runtime(String),
    Return(Value),
    Break,
    Continue,
}

impl fmt::Display for VmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VmError::Runtime(message) => write!(f, "RuntimeError: {message}"),
            VmError::Return(_) => write!(f, "RuntimeError: return outside function"),
            VmError::Break => write!(f, "RuntimeError: break outside loop"),
            VmError::Continue => write!(f, "RuntimeError: continue outside loop"),
        }
    }
}

pub type EvalResult = Result<Value, VmError>;

const MAX_CALL_DEPTH: usize = 1000;

#[derive(Clone)]
pub enum Value {
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(String),
    Unit,
    List(Arc<Mutex<Vec<Value>>>),
    Tuple(Vec<Value>),
    Struct(Arc<Mutex<StructInst>>),
    Enum(Arc<EnumInst>),
    Range(i64, i64),
    Fn(Arc<LpFn>),
    Builtin(&'static str),
    /// Handle to a spawned task running on its own thread.
    Handle(TaskHandle),
    /// Internal iterator for `for ... in` loops; never user-visible.
    Iter(Arc<Mutex<IterState>>),
}

pub(crate) enum IterState {
    Range { next: i64, end: i64 },
    List { items: Vec<Value>, index: usize },
    Chars { chars: Vec<Value>, index: usize },
    Tuple { items: Vec<Value>, index: usize },
}

impl IterState {
    /// Returns the next element, or `None` when exhausted.
    pub(crate) fn next(&mut self) -> Option<Value> {
        match self {
            IterState::Range { next, end } => {
                if next > end {
                    None
                } else {
                    let value = Value::Int(*next);
                    *next += 1;
                    Some(value)
                }
            }
            IterState::List { items, index } | IterState::Tuple { items, index } => {
                if *index >= items.len() {
                    None
                } else {
                    let value = items[*index].clone();
                    *index += 1;
                    Some(value)
                }
            }
            IterState::Chars { chars, index } => {
                if *index >= chars.len() {
                    None
                } else {
                    let value = chars[*index].clone();
                    *index += 1;
                    Some(value)
                }
            }
        }
    }
}

/// Builds an iterator over the iterable Stage 0 values.
pub(crate) fn make_iter(value: &Value) -> Result<Value, VmError> {
    let state = match value {
        Value::Range(start, end) => IterState::Range {
            next: *start,
            end: *end,
        },
        Value::List(list) => IterState::List {
            items: list.lock().expect("value lock").clone(),
            index: 0,
        },
        Value::Tuple(items) => IterState::Tuple {
            items: items.clone(),
            index: 0,
        },
        Value::Str(text) => IterState::Chars {
            chars: text.chars().map(|c| Value::Str(c.to_string())).collect(),
            index: 0,
        },
        other => {
            return Err(VmError::Runtime(format!(
                "for-in requires a range, list, tuple, or string, got {}",
                display(other)
            )));
        }
    };
    Ok(Value::Iter(Arc::new(Mutex::new(state))))
}

/// Shared state for one spawned task: the result slot plus a signal so
/// `await` can block until the thread finishes.
#[derive(Clone)]
pub struct TaskHandle {
    slot: Arc<Mutex<TaskState>>,
    signal: Arc<(Mutex<bool>, Condvar)>,
}

enum TaskState {
    Running,
    Done(Value),
    Failed(String),
}

impl TaskState {
    fn clone_state(&self) -> TaskState {
        match self {
            TaskState::Running => TaskState::Running,
            TaskState::Done(value) => TaskState::Done(value.clone()),
            TaskState::Failed(message) => TaskState::Failed(message.clone()),
        }
    }
}

impl TaskHandle {
    pub(crate) fn new() -> Self {
        Self {
            slot: Arc::new(Mutex::new(TaskState::Running)),
            signal: Arc::new((Mutex::new(false), Condvar::new())),
        }
    }

    pub(crate) fn finish(self, outcome: Result<Value, VmError>) {
        let value = match outcome {
            Ok(value) => TaskState::Done(value),
            Err(VmError::Runtime(message)) => TaskState::Failed(message),
            Err(VmError::Return(value)) => TaskState::Done(value),
            Err(VmError::Break) => TaskState::Failed("break outside loop".into()),
            Err(VmError::Continue) => TaskState::Failed("continue outside loop".into()),
        };
        *self.slot.lock().expect("task slot") = value;
        let (flag, signal) = &*self.signal;
        *flag.lock().expect("task flag") = true;
        signal.notify_all();
    }

    pub(crate) fn wait(self) -> EvalResult {
        let (flag, signal) = &*self.signal;
        let mut done = flag.lock().expect("task flag");
        while !*done {
            done = signal.wait(done).expect("task signal");
        }
        let state = self.slot.lock().expect("task slot").clone_state();
        match state {
            TaskState::Done(value) => Ok(value),
            TaskState::Failed(message) => Err(VmError::Runtime(message)),
            TaskState::Running => Err(VmError::Runtime("task finished without a result".into())),
        }
    }
}

pub struct StructInst {
    pub type_name: String,
    /// Insertion-ordered so display matches the Python runtime.
    pub fields: Vec<(String, Value)>,
}

pub struct EnumInst {
    pub type_name: String,
    pub variant: String,
    pub args: Vec<Value>,
}

pub struct LpFn {
    pub name: String,
    pub params: Vec<String>,
    pub body: Vec<Stmt>,
    pub env: Env,
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", display(self))
    }
}

impl fmt::Debug for StructInst {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {{ ... }}", self.type_name)
    }
}

impl fmt::Debug for EnumInst {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}::{}", self.type_name, self.variant)
    }
}

impl fmt::Debug for LpFn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<fn {}>", self.name)
    }
}

pub type Env = Arc<Mutex<EnvInner>>;

#[derive(Default)]
pub struct EnvInner {
    vars: HashMap<String, Value>,
    parent: Option<Env>,
}

impl EnvInner {
    pub(crate) fn new_child(parent: Env) -> Env {
        Arc::new(Mutex::new(EnvInner {
            vars: HashMap::new(),
            parent: Some(parent),
        }))
    }
}

pub(crate) fn env_lookup(env: &Env, name: &str) -> Option<Value> {
    let mut current = Some(env.clone());
    while let Some(cell) = current {
        if let Some(value) = cell.lock().expect("value lock").vars.get(name) {
            return Some(value.clone());
        }
        current = cell.lock().expect("value lock").parent.clone();
    }
    None
}

pub(crate) fn env_define(env: &Env, name: &str, value: Value) {
    env.lock()
        .expect("value lock")
        .vars
        .insert(name.to_string(), value);
}

/// Assigns to an existing binding, searching enclosing scopes like Python.
pub(crate) fn env_assign(env: &Env, name: &str, value: Value) -> Result<(), VmError> {
    let mut current = Some(env.clone());
    while let Some(cell) = current {
        if cell.lock().expect("value lock").vars.contains_key(name) {
            cell.lock()
                .expect("value lock")
                .vars
                .insert(name.to_string(), value);
            return Ok(());
        }
        current = cell.lock().expect("value lock").parent.clone();
    }
    Err(VmError::Runtime(format!("undefined variable '{name}'")))
}

pub struct Interpreter {
    depth: usize,
    /// Inherent methods registered from `impl Type { fn method(self) .. }`.
    methods: std::collections::HashMap<(String, String), Arc<LpFn>>,
}

impl Interpreter {
    pub fn new() -> Self {
        Self {
            depth: 0,
            methods: std::collections::HashMap::new(),
        }
    }

    pub fn run_programs(&mut self, programs: &[Vec<AstNode<Item>>]) -> Result<(), VmError> {
        let globals: Env = Arc::new(Mutex::new(EnvInner::default()));
        self.install_builtins(&globals);
        for program in programs {
            self.exec_items(program, &globals)?;
        }
        // The parser groups top-level statements into a synthetic function;
        // its body runs directly in the global environment (like the Python
        // runtime) so spawned functions can see script-level variables.
        if let Some(Value::Fn(lp_fn)) = env_lookup(&globals, "__top_level") {
            let outcome = self.exec_block(&lp_fn.body, &globals);
            match outcome {
                Ok(()) => {}
                Err(VmError::Return(_)) => {}
                Err(err) => return Err(err),
            }
        }
        Ok(())
    }

    fn install_builtins(&self, env: &Env) {
        const BUILTINS: [&str; 13] = [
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
        for name in BUILTINS {
            env_define(env, name, Value::Builtin(name));
        }
    }

    fn exec_items(&mut self, items: &[AstNode<Item>], env: &Env) -> Result<(), VmError> {
        for item in items {
            self.exec_item(&item.node, env)?;
        }
        Ok(())
    }

    fn exec_item(&mut self, item: &Item, env: &Env) -> Result<(), VmError> {
        match item {
            Item::Fn(function) => {
                let params = function.sig.params.iter().map(|p| p.name.clone()).collect();
                let lp_fn = LpFn {
                    name: function.name.clone(),
                    params,
                    body: function.body.stmts.clone(),
                    env: env.clone(),
                };
                env_define(env, &function.name, Value::Fn(Arc::new(lp_fn)));
                Ok(())
            }
            Item::Impl(impl_item) => {
                let type_name = type_path_name(&impl_item.for_ty);
                for kind in &impl_item.items {
                    let ast::ImplItemKind::Fn(function) = kind else {
                        continue;
                    };
                    if function.sig.params.first().map(|p| p.name.as_str()) != Some("self") {
                        continue;
                    }
                    let params = function.sig.params.iter().map(|p| p.name.clone()).collect();
                    let lp_fn = LpFn {
                        name: function.name.clone(),
                        params,
                        body: function.body.stmts.clone(),
                        env: env.clone(),
                    };
                    self.methods
                        .insert((type_name.clone(), function.name.clone()), Arc::new(lp_fn));
                }
                Ok(())
            }
            Item::Use(_) | Item::Mod(_) | Item::Struct(_) | Item::Enum(_) | Item::Trait(_) => {
                Ok(())
            }
            other => Err(VmError::Runtime(format!(
                "the Rust runtime does not support top-level {kind} yet",
                kind = item_kind(other)
            ))),
        }
    }
}

impl Interpreter {
    fn exec_block(&mut self, stmts: &[Stmt], env: &Env) -> Result<(), VmError> {
        for stmt in stmts {
            self.exec_stmt(stmt, env)?;
        }
        Ok(())
    }

    fn exec_stmt(&mut self, stmt: &Stmt, env: &Env) -> Result<(), VmError> {
        match stmt {
            Stmt::Empty => Ok(()),
            Stmt::Item(item) => self.exec_item(item, env),
            Stmt::Let { pattern, value, .. } => {
                let val = self.eval(value, env)?;
                self.bind_pattern(pattern, val, env)
            }
            Stmt::Expr(expr) => match expr {
                Expr::Break(_) => Err(VmError::Break),
                Expr::Continue => Err(VmError::Continue),
                Expr::Return(value) => {
                    let val = match value {
                        Some(inner) => self.eval(inner, env)?,
                        None => Value::Unit,
                    };
                    Err(VmError::Return(val))
                }
                Expr::While(cond, body) => self.run_while(cond, &body.stmts, env),
                Expr::For(pattern, iterable, body) => {
                    self.run_for(pattern, iterable, &body.stmts, env)
                }
                Expr::If(cond, then_body, else_body) => {
                    if let Some(branch) =
                        self.pick_branch(cond, then_body, else_body.as_deref(), env)?
                    {
                        self.exec_block(&branch.stmts, env)?;
                    }
                    Ok(())
                }
                _ => {
                    self.eval(expr, env)?;
                    Ok(())
                }
            },
        }
    }

    fn run_while(&mut self, cond: &Expr, body: &[Stmt], env: &Env) -> Result<(), VmError> {
        loop {
            match self.eval(cond, env)? {
                Value::Bool(true) => {}
                Value::Bool(false) => return Ok(()),
                _ => return Err(VmError::Runtime("while condition must be a bool".into())),
            }
            match self.exec_block_captured(body, env) {
                Ok(()) => {}
                Err(VmError::Break) => return Ok(()),
                Err(VmError::Continue) => continue,
                Err(err) => return Err(err),
            }
        }
    }

    fn run_for(
        &mut self,
        pattern: &Pattern,
        iterable: &Expr,
        body: &[Stmt],
        env: &Env,
    ) -> Result<(), VmError> {
        let items: Vec<Value> = match self.eval(iterable, env)? {
            Value::Range(start, end) => (start..=end).map(Value::Int).collect(),
            Value::List(list) => list.lock().expect("value lock").clone(),
            Value::Tuple(tuple) => tuple,
            Value::Str(text) => text.chars().map(|c| Value::Str(c.to_string())).collect(),
            _ => {
                return Err(VmError::Runtime(
                    "for-in requires a range, list, tuple, or string".into(),
                ));
            }
        };
        for value in items {
            let loop_env = EnvInner::new_child(env.clone());
            self.bind_pattern(pattern, value, &loop_env)?;
            match self.exec_block_captured(body, &loop_env) {
                Ok(()) => {}
                Err(VmError::Break) => return Ok(()),
                Err(VmError::Continue) => continue,
                Err(err) => return Err(err),
            }
        }
        Ok(())
    }

    /// Runs a block, converting `Escaped` control-flow errors back into flow
    /// values so loops and function bodies can react to them.
    fn exec_block_captured(&mut self, stmts: &[Stmt], env: &Env) -> Result<(), VmError> {
        self.exec_block(stmts, env)
    }

    fn pick_branch<'a>(
        &mut self,
        cond: &Expr,
        then_body: &'a ast::BlockExpr,
        else_body: Option<&'a ast::BlockExpr>,
        env: &Env,
    ) -> Result<Option<&'a ast::BlockExpr>, VmError> {
        match self.eval(cond, env)? {
            Value::Bool(true) => Ok(Some(then_body)),
            Value::Bool(false) => Ok(else_body),
            _ => Err(VmError::Runtime("if condition must be a bool".into())),
        }
    }

    fn bind_pattern(&mut self, pattern: &Pattern, value: Value, env: &Env) -> Result<(), VmError> {
        let mut bindings = Vec::new();
        if !match_pattern(pattern, &value, &mut bindings) {
            return Err(VmError::Runtime(
                "pattern matching failed in variable declaration".into(),
            ));
        }
        for (name, bound) in bindings {
            env_define(env, &name, bound);
        }
        Ok(())
    }
}

/// Matches a pattern against a value, collecting `name -> value` bindings.
pub(crate) fn match_pattern(
    pattern: &Pattern,
    value: &Value,
    out: &mut Vec<(String, Value)>,
) -> bool {
    match (pattern, value) {
        (Pattern::Wildcard, _) => true,
        (Pattern::Var(name), _) => {
            out.push((name.clone(), value.clone()));
            true
        }
        (Pattern::Binding { name, pattern }, _) => {
            out.push((name.clone(), value.clone()));
            match_pattern(pattern, value, out)
        }
        (Pattern::Literal(expected), actual) => values_equal(&literal_value(expected), actual),
        (Pattern::Tuple(patterns), Value::Tuple(items)) => {
            patterns.len() == items.len()
                && patterns
                    .iter()
                    .zip(items)
                    .all(|(p, v)| match_pattern(p, v, out))
        }
        (Pattern::Array(patterns), Value::List(list)) => {
            let items = list.lock().expect("value lock");
            patterns.len() == items.len()
                && patterns
                    .iter()
                    .zip(items.iter())
                    .all(|(p, v)| match_pattern(p, v, out))
        }
        (Pattern::Constructor { path, args }, Value::Enum(instance)) => {
            let variant_matches = path.segments.last() == Some(&instance.variant);
            let type_matches =
                path.segments.len() < 2 || path.segments.first() == Some(&instance.type_name);
            variant_matches
                && type_matches
                && args.len() == instance.args.len()
                && args
                    .iter()
                    .zip(instance.args.iter())
                    .all(|(p, v)| match_pattern(p, v, out))
        }
        _ => false,
    }
}

impl Interpreter {
    fn eval_binary(&mut self, op: BinOp, left: &Expr, right: &Expr, env: &Env) -> EvalResult {
        // Short-circuit before evaluating the right operand.
        if matches!(op, BinOp::And | BinOp::Or) {
            let lhs = match self.eval(left, env)? {
                Value::Bool(b) => b,
                _ => return Err(VmError::Runtime("logical operators require bools".into())),
            };
            return match (op, lhs) {
                (BinOp::And, false) => Ok(Value::Bool(false)),
                (BinOp::Or, true) => Ok(Value::Bool(true)),
                _ => match self.eval(right, env)? {
                    Value::Bool(b) => Ok(Value::Bool(b)),
                    _ => Err(VmError::Runtime("logical operators require bools".into())),
                },
            };
        }

        let lhs = self.eval(left, env)?;
        let rhs = self.eval(right, env)?;
        apply_binary(op, lhs, rhs)
    }
}

/// Applies a non-short-circuit binary operator to two values.
pub(crate) fn apply_binary(op: BinOp, lhs: Value, rhs: Value) -> EvalResult {
    match op {
        BinOp::Add => add_values(&lhs, &rhs),
        BinOp::Sub => checked_arith(&lhs, &rhs, |a, b| a.checked_sub(b), |a, b| a - b),
        BinOp::Mul => checked_arith(&lhs, &rhs, |a, b| a.checked_mul(b), |a, b| a * b),
        BinOp::Div => match (&lhs, &rhs) {
            (Value::Int(a), Value::Int(b)) => {
                if *b == 0 {
                    Err(VmError::Runtime("division by zero".into()))
                } else {
                    // Python-style floor division for int operands.
                    match a.checked_div_euclid(*b) {
                        Some(value) => Ok(Value::Int(value)),
                        None => Err(VmError::Runtime("integer overflow in division".into())),
                    }
                }
            }
            (Value::Float(a), Value::Float(b)) => float_div(*a, *b),
            (Value::Int(a), Value::Float(b)) => float_div(*a as f64, *b),
            (Value::Float(a), Value::Int(b)) => float_div(*a, *b as f64),
            _ => Err(VmError::Runtime(format!(
                "cannot divide {} by {}",
                display(&lhs),
                display(&rhs)
            ))),
        },
        BinOp::Rem => match (&lhs, &rhs) {
            (Value::Int(a), Value::Int(b)) => {
                if *b == 0 {
                    Err(VmError::Runtime("division by zero".into()))
                } else {
                    match a.checked_rem_euclid(*b) {
                        Some(value) => Ok(Value::Int(value)),
                        None => Err(VmError::Runtime("integer overflow in remainder".into())),
                    }
                }
            }
            _ => arith(&lhs, &rhs, |a, b| a % b, |a, b| a % b),
        },
        BinOp::Eq => Ok(Value::Bool(values_equal(&lhs, &rhs))),
        BinOp::Ne => Ok(Value::Bool(!values_equal(&lhs, &rhs))),
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => compare(&lhs, &rhs, op),
        other => Err(VmError::Runtime(format!(
            "operator {other:?} is not supported by the Rust runtime yet"
        ))),
    }
}

fn add_values(lhs: &Value, rhs: &Value) -> EvalResult {
    match (lhs, rhs) {
        (Value::Str(a), Value::Str(b)) => Ok(Value::Str(format!("{a}{b}"))),
        (Value::List(a), Value::List(b)) => {
            let mut items = a.lock().expect("value lock").clone();
            items.extend(b.lock().expect("value lock").iter().cloned());
            Ok(Value::List(Arc::new(Mutex::new(items))))
        }
        _ => checked_arith(lhs, rhs, |a, b| a.checked_add(b), |a, b| a + b),
    }
}

/// Like `arith`, but integer overflow becomes a runtime error instead of a
/// panic in debug or a silent wrap in release builds.
fn checked_arith(
    lhs: &Value,
    rhs: &Value,
    int_op: impl FnOnce(i64, i64) -> Option<i64>,
    float_op: impl FnOnce(f64, f64) -> f64,
) -> EvalResult {
    match (lhs, rhs) {
        (Value::Int(a), Value::Int(b)) => match int_op(*a, *b) {
            Some(value) => Ok(Value::Int(value)),
            None => Err(VmError::Runtime("integer overflow".into())),
        },
        (Value::Float(a), Value::Float(b)) => Ok(Value::Float(float_op(*a, *b))),
        (Value::Int(a), Value::Float(b)) => Ok(Value::Float(float_op(*a as f64, *b))),
        (Value::Float(a), Value::Int(b)) => Ok(Value::Float(float_op(*a, *b as f64))),
        _ => Err(VmError::Runtime(format!(
            "cannot apply arithmetic to {} and {}",
            display(lhs),
            display(rhs)
        ))),
    }
}

pub(crate) fn float_div(a: f64, b: f64) -> EvalResult {
    if b == 0.0 {
        Err(VmError::Runtime("division by zero".into()))
    } else {
        Ok(Value::Float(a / b))
    }
}

/// Applies the given integer or float operation after numeric coercion.
fn arith(
    lhs: &Value,
    rhs: &Value,
    int_op: impl FnOnce(i64, i64) -> i64,
    float_op: impl FnOnce(f64, f64) -> f64,
) -> EvalResult {
    match (lhs, rhs) {
        (Value::Int(a), Value::Int(b)) => Ok(Value::Int(int_op(*a, *b))),
        (Value::Float(a), Value::Float(b)) => Ok(Value::Float(float_op(*a, *b))),
        (Value::Int(a), Value::Float(b)) => Ok(Value::Float(float_op(*a as f64, *b))),
        (Value::Float(a), Value::Int(b)) => Ok(Value::Float(float_op(*a, *b as f64))),
        _ => Err(VmError::Runtime(format!(
            "cannot apply arithmetic to {} and {}",
            display(lhs),
            display(rhs)
        ))),
    }
}

fn compare(lhs: &Value, rhs: &Value, op: BinOp) -> EvalResult {
    let ordering = match (lhs, rhs) {
        (Value::Int(a), Value::Int(b)) => a.cmp(b),
        (Value::Float(a), Value::Float(b)) => a
            .partial_cmp(b)
            .ok_or_else(|| VmError::Runtime("cannot compare NaN".into()))?,
        (Value::Int(a), Value::Float(b)) => (*a as f64)
            .partial_cmp(b)
            .unwrap_or(std::cmp::Ordering::Equal),
        (Value::Float(a), Value::Int(b)) => a
            .partial_cmp(&(*b as f64))
            .unwrap_or(std::cmp::Ordering::Equal),
        (Value::Str(a), Value::Str(b)) => a.cmp(b),
        _ => {
            return Err(VmError::Runtime(format!(
                "cannot compare {} with {}",
                display(lhs),
                display(rhs)
            )));
        }
    };
    let result = match op {
        BinOp::Lt => ordering == std::cmp::Ordering::Less,
        BinOp::Le => ordering != std::cmp::Ordering::Greater,
        BinOp::Gt => ordering == std::cmp::Ordering::Greater,
        BinOp::Ge => ordering != std::cmp::Ordering::Less,
        _ => unreachable!("compare only receives ordering operators"),
    };
    Ok(Value::Bool(result))
}

pub fn values_equal(lhs: &Value, rhs: &Value) -> bool {
    match (lhs, rhs) {
        (Value::Int(a), Value::Int(b)) => a == b,
        (Value::Float(a), Value::Float(b)) => a == b,
        (Value::Int(a), Value::Float(b)) | (Value::Float(b), Value::Int(a)) => (*a as f64) == *b,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Str(a), Value::Str(b)) => a == b,
        (Value::Unit, Value::Unit) => true,
        (Value::Tuple(a), Value::Tuple(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| values_equal(x, y))
        }
        (Value::List(a), Value::List(b)) => {
            let x = a.lock().expect("value lock");
            let y = b.lock().expect("value lock");
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(i, j)| values_equal(i, j))
        }
        (Value::Struct(a), Value::Struct(b)) => {
            let x = a.lock().expect("value lock");
            let y = b.lock().expect("value lock");
            x.type_name == y.type_name
                && x.fields.len() == y.fields.len()
                && x.fields
                    .iter()
                    .zip(y.fields.iter())
                    .all(|((ka, va), (kb, vb))| ka == kb && values_equal(va, vb))
        }
        (Value::Enum(a), Value::Enum(b)) => {
            a.type_name == b.type_name
                && a.variant == b.variant
                && a.args.len() == b.args.len()
                && a.args
                    .iter()
                    .zip(b.args.iter())
                    .all(|(x, y)| values_equal(x, y))
        }
        (Value::Range(a, b), Value::Range(c, d)) => a == c && b == d,
        (Value::Handle(_), _) | (_, Value::Handle(_)) => false,
        _ => false,
    }
}

fn literal_value(literal: &ast::Literal) -> Value {
    match literal {
        ast::Literal::Int(n) => Value::Int(*n),
        ast::Literal::Float(f) => Value::Float(*f),
        ast::Literal::Str(s) => Value::Str(s.clone()),
        ast::Literal::Char(c) => Value::Str(c.to_string()),
        ast::Literal::Bool(b) => Value::Bool(*b),
        ast::Literal::Underscore => Value::Unit,
    }
}

impl Interpreter {
    fn eval(&mut self, expr: &Expr, env: &Env) -> EvalResult {
        match expr {
            Expr::Literal(literal) => Ok(literal_value(literal)),
            Expr::Var(name) => {
                if let Some(value) = env_lookup(env, name) {
                    return Ok(value);
                }
                // `Type::Variant` reads as an enum value before it is called.
                if name.contains("::") {
                    let segments: Vec<&str> = name.split("::").collect();
                    return Ok(Value::Enum(Arc::new(EnumInst {
                        type_name: segments[0].to_string(),
                        variant: segments[segments.len() - 1].to_string(),
                        args: Vec::new(),
                    })));
                }
                Err(VmError::Runtime(format!("undefined variable '{name}'")))
            }
            Expr::TupleLit(elements) => {
                let mut values = Vec::with_capacity(elements.len());
                for element in elements {
                    values.push(self.eval(element, env)?);
                }
                Ok(Value::Tuple(values))
            }
            Expr::ArrayLit(elements) => {
                let mut values = Vec::with_capacity(elements.len());
                for element in elements {
                    values.push(self.eval(element, env)?);
                }
                Ok(Value::List(Arc::new(Mutex::new(values))))
            }
            Expr::StructLit { path, fields } => {
                let type_name = path.segments.join("::");
                let mut bound = Vec::with_capacity(fields.len());
                for field in fields {
                    bound.push((field.name.clone(), self.eval(&field.value, env)?));
                }
                Ok(Value::Struct(Arc::new(Mutex::new(StructInst {
                    type_name,
                    fields: bound,
                }))))
            }
            Expr::Field(base, name) => {
                let target = self.eval(base, env)?;
                field_get(&target, name)
            }
            Expr::Index(base, index) => {
                let target = self.eval(base, env)?;
                let index = self.eval(index, env)?;
                index_get(&target, &index)
            }
            Expr::Binary(op, left, right) => self.eval_binary(*op, left, right, env),
            Expr::Unary(op, operand) => {
                let value = self.eval(operand, env)?;
                match op {
                    UnOp::Neg => match value {
                        Value::Int(n) => n
                            .checked_neg()
                            .map(Value::Int)
                            .ok_or_else(|| VmError::Runtime("integer overflow in negation".into())),
                        Value::Float(f) => Ok(Value::Float(-f)),
                        _ => Err(VmError::Runtime("unary '-' requires a number".into())),
                    },
                    UnOp::Not => match value {
                        Value::Bool(b) => Ok(Value::Bool(!b)),
                        _ => Err(VmError::Runtime("unary '!' requires a bool".into())),
                    },
                    other => Err(VmError::Runtime(format!(
                        "operator {other:?} is not supported by the Rust runtime yet"
                    ))),
                }
            }
            Expr::Assign(target, value) => {
                let val = self.eval(value, env)?;
                self.assign_to(target, val, env)?;
                Ok(Value::Unit)
            }
            Expr::Try(operand) => {
                let value = self.eval(operand, env)?;
                self.try_operator(value)
            }
            Expr::Range(start, end) => {
                let start = self.eval(start, env)?;
                let end = self.eval(end, env)?;
                match (start, end) {
                    (Value::Int(a), Value::Int(b)) => Ok(Value::Range(a, b)),
                    _ => Err(VmError::Runtime("range bounds must be ints".into())),
                }
            }
            Expr::If(cond, then_body, else_body) => {
                match self.pick_branch(cond, then_body, else_body.as_deref(), env)? {
                    Some(branch) => self.eval_block_expr(branch, env),
                    None => Ok(Value::Unit),
                }
            }
            Expr::Match(scrutinee, arms) => self.eval_match(scrutinee, arms, env),
            Expr::Block(block) => self.eval_block_expr(block, env),
            Expr::Call(callee, args) => {
                let function = self.eval(callee, env)?;
                let mut values = Vec::with_capacity(args.len());
                for arg in args {
                    values.push(self.eval(arg, env)?);
                }
                self.call_value(&function, values)
            }
            Expr::Closure { params, body, .. } => {
                let param_names: Vec<String> = params.iter().map(|p| p.name.clone()).collect();
                let body_stmts: Vec<Stmt> = match body.as_ref() {
                    Expr::Block(block) => block.stmts.clone(),
                    other => vec![Stmt::Expr(Expr::Return(Some(Box::new(other.clone()))))],
                };
                Ok(Value::Fn(Arc::new(LpFn {
                    name: "<closure>".to_string(),
                    params: param_names,
                    body: body_stmts,
                    env: env.clone(),
                })))
            }
            Expr::MethodCall(base, name, args) => {
                let target = self.eval(base, env)?;
                let mut values = Vec::with_capacity(args.len());
                for arg in args {
                    values.push(self.eval(arg, env)?);
                }
                if let Value::Struct(instance) = &target {
                    let type_name = instance.lock().expect("value lock").type_name.clone();
                    if let Some(lp_fn) = self.methods.get(&(type_name, name.clone())).cloned() {
                        let mut call_args = vec![target.clone()];
                        call_args.extend(values);
                        return self.call_function(&lp_fn, call_args);
                    }
                }
                dispatch_method(&target, name, values)
            }
            Expr::Spawn(operand) => {
                // `spawn f(args)` evaluates the callee and arguments here,
                // then runs the call on its own thread.
                if let Expr::Call(callee, args) = operand.as_ref() {
                    let function = self.eval(callee, env)?;
                    let mut values = Vec::with_capacity(args.len());
                    for arg in args {
                        values.push(self.eval(arg, env)?);
                    }
                    return self.spawn_call(function, values);
                }
                let value = self.eval(operand, env)?;
                let handle = TaskHandle::new();
                handle.clone().finish(Ok(value));
                Ok(Value::Handle(handle))
            }
            Expr::Await(operand) => {
                let value = self.eval(operand, env)?;
                match value {
                    Value::Handle(handle) => handle.wait(),
                    // Awaiting a plain value (e.g. a direct async call) is a no-op.
                    other => Ok(other),
                }
            }
            other => Err(VmError::Runtime(format!(
                "{kind} is not supported by the Rust runtime yet",
                kind = expr_kind(other)
            ))),
        }
    }

    fn eval_block_expr(&mut self, block: &ast::BlockExpr, env: &Env) -> EvalResult {
        let block_env = EnvInner::new_child(env.clone());
        let mut last = Value::Unit;
        for stmt in &block.stmts {
            self.exec_stmt(stmt, &block_env)?;
            last = Value::Unit;
        }
        Ok(last)
    }

    fn eval_match(&mut self, scrutinee: &Expr, arms: &[ast::MatchArm], env: &Env) -> EvalResult {
        let value = self.eval(scrutinee, env)?;
        for arm in arms {
            let arm_env = EnvInner::new_child(env.clone());
            let mut bindings = Vec::new();
            if !match_pattern(&arm.pattern, &value, &mut bindings) {
                continue;
            }
            for (name, bound) in bindings {
                env_define(&arm_env, &name, bound);
            }
            if let Some(guard) = &arm.guard {
                match self.eval(guard, &arm_env)? {
                    Value::Bool(true) => {}
                    Value::Bool(false) => continue,
                    _ => return Err(VmError::Runtime("match guard must be a bool".into())),
                }
            }
            return self.eval(&arm.body, &arm_env);
        }
        Err(VmError::Runtime(format!(
            "no match arm matched {}",
            display(&value)
        )))
    }

    fn try_operator(&mut self, value: Value) -> EvalResult {
        let Value::Enum(instance) = &value else {
            return Err(VmError::Runtime(
                "operator '?' can only be used on Result or Option".into(),
            ));
        };
        match instance.variant.as_str() {
            "Ok" | "Some" => {
                if instance.args.len() != 1 {
                    return Err(VmError::Runtime(format!(
                        "{}::{} must carry exactly one value",
                        instance.type_name, instance.variant
                    )));
                }
                Ok(instance.args[0].clone())
            }
            // `?` on an error or None propagates the whole value to the caller.
            "Err" | "None" => Err(VmError::Return(value.clone())),
            _ => Err(VmError::Runtime(
                "operator '?' can only be used on Result or Option".into(),
            )),
        }
    }

    fn assign_to(&mut self, target: &Expr, value: Value, env: &Env) -> Result<(), VmError> {
        match target {
            Expr::Var(name) => env_assign(env, name, value),
            Expr::Index(base, index) => {
                let container = self.eval(base, env)?;
                let idx = self.eval(index, env)?;
                index_set(&container, &idx, value)
            }
            Expr::Field(base, name) => {
                let container = self.eval(base, env)?;
                field_set(&container, name, value)
            }
            _ => Err(VmError::Runtime("invalid assignment target".into())),
        }
    }

    fn call_value(&mut self, function: &Value, args: Vec<Value>) -> EvalResult {
        match function {
            Value::Builtin(name) => self.call_builtin(name, args),
            Value::Fn(lp_fn) => self.call_function(lp_fn, args),
            // Calling a bare enum value constructs a payload variant.
            Value::Enum(instance) if instance.args.is_empty() => {
                Ok(Value::Enum(Arc::new(EnumInst {
                    type_name: instance.type_name.clone(),
                    variant: instance.variant.clone(),
                    args,
                })))
            }
            other => Err(VmError::Runtime(format!(
                "{} is not callable",
                display(other)
            ))),
        }
    }

    /// Runs `function(args)` on a dedicated thread and returns a handle.
    fn spawn_call(&mut self, function: Value, args: Vec<Value>) -> EvalResult {
        // Verify the callee is callable before spawning so errors surface on
        // the calling thread.
        match &function {
            Value::Fn(_) | Value::Builtin(_) | Value::Enum(_) => {}
            other => {
                return Err(VmError::Runtime(format!(
                    "{} is not callable",
                    display(other)
                )));
            }
        }
        let handle = TaskHandle::new();
        let thread_handle = handle.clone();
        std::thread::spawn(move || {
            let mut task = Interpreter::new();
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                task.call_value(&function, args)
            }))
            .unwrap_or_else(|payload| {
                Err(VmError::Runtime(format!(
                    "task panicked: {}",
                    panic_message(payload)
                )))
            });
            thread_handle.finish(outcome);
        });
        Ok(Value::Handle(handle))
    }

    pub(crate) fn call_function(&mut self, lp_fn: &Arc<LpFn>, args: Vec<Value>) -> EvalResult {
        if self.depth >= MAX_CALL_DEPTH {
            return Err(VmError::Runtime("maximum recursion depth exceeded".into()));
        }
        if args.len() != lp_fn.params.len() {
            return Err(VmError::Runtime(format!(
                "{}() expects {} argument(s), got {}",
                lp_fn.name,
                lp_fn.params.len(),
                args.len()
            )));
        }
        let call_env = EnvInner::new_child(lp_fn.env.clone());
        for (param, value) in lp_fn.params.iter().zip(args) {
            env_define(&call_env, param, value);
        }
        self.depth += 1;
        let outcome = self.exec_block(&lp_fn.body, &call_env);
        self.depth -= 1;
        match outcome {
            Ok(()) => Ok(Value::Unit),
            Err(VmError::Return(value)) => Ok(value),
            Err(err) => Err(err),
        }
    }
}

impl Interpreter {
    fn call_builtin(&mut self, name: &str, args: Vec<Value>) -> EvalResult {
        dispatch_builtin(name, args)
    }
}

pub(crate) fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        return (*text).to_string();
    }
    if let Some(text) = payload.downcast_ref::<String>() {
        return text.clone();
    }
    "unknown panic".to_string()
}

pub(crate) fn dispatch_method(target: &Value, name: &str, args: Vec<Value>) -> EvalResult {
    fn expect_str(arg: Option<&Value>) -> Result<String, VmError> {
        match arg {
            Some(Value::Str(text)) => Ok(text.clone()),
            _ => Err(VmError::Runtime("argument must be a string".into())),
        }
    }
    match (target, name) {
        (Value::Str(text), "upper") if args.is_empty() => Ok(Value::Str(text.to_uppercase())),
        (Value::Str(text), "lower") if args.is_empty() => Ok(Value::Str(text.to_lowercase())),
        (Value::Str(text), "trim") if args.is_empty() => Ok(Value::Str(text.trim().to_string())),
        (Value::Str(text), "contains") => {
            let needle = expect_str(args.first())?;
            Ok(Value::Bool(text.contains(&needle)))
        }
        (Value::Str(text), "starts_with") => {
            let prefix = expect_str(args.first())?;
            Ok(Value::Bool(text.starts_with(&prefix)))
        }
        (Value::Str(text), "ends_with") => {
            let suffix = expect_str(args.first())?;
            Ok(Value::Bool(text.ends_with(&suffix)))
        }
        (Value::Str(text), "split") => {
            let separator = expect_str(args.first())?;
            let parts: Vec<Value> = text
                .split(&separator)
                .map(|part| Value::Str(part.to_string()))
                .collect();
            Ok(Value::List(Arc::new(Mutex::new(parts))))
        }
        (Value::List(list), "append" | "push") if args.len() == 1 => {
            list.lock().expect("value lock").push(args[0].clone());
            Ok(Value::Unit)
        }
        (Value::List(list), "contains") if args.len() == 1 => {
            let items = list.lock().expect("value lock");
            Ok(Value::Bool(
                items.iter().any(|item| values_equal(item, &args[0])),
            ))
        }
        (Value::Str(_) | Value::List(_), other) => Err(VmError::Runtime(format!(
            "unknown method '{other}' or wrong argument count"
        ))),
        (other, _) => Err(VmError::Runtime(format!(
            "cannot call method '{name}' on {}",
            display(other)
        ))),
    }
}

pub(crate) fn dispatch_builtin(name: &str, args: Vec<Value>) -> EvalResult {
    {
        match name {
            "println" => {
                let line = args.iter().map(display).collect::<Vec<_>>().join(" ");
                println!("{line}");
                Ok(Value::Unit)
            }
            "print" => {
                let line = args.iter().map(display).collect::<Vec<_>>().join(" ");
                print!("{line}");
                Ok(Value::Unit)
            }
            "assert" => {
                if args.is_empty() || args.len() > 2 {
                    return Err(VmError::Runtime(
                        "assert() expects a condition and an optional message".into(),
                    ));
                }
                let message = match args.get(1) {
                    Some(Value::Str(text)) => text.clone(),
                    Some(_) => "assertion message must be a string".into(),
                    None => "Assertion failed".into(),
                };
                match &args[0] {
                    Value::Bool(true) => Ok(Value::Bool(true)),
                    Value::Bool(false) => {
                        Err(VmError::Runtime(format!("assert failed: {message}")))
                    }
                    _ => Err(VmError::Runtime(
                        "assert() requires a bool condition".into(),
                    )),
                }
            }
            "len" => match args.as_slice() {
                [Value::List(list)] => {
                    Ok(Value::Int(list.lock().expect("value lock").len() as i64))
                }
                [Value::Str(text)] => Ok(Value::Int(text.chars().count() as i64)),
                [Value::Tuple(items)] => Ok(Value::Int(items.len() as i64)),
                _ => Err(VmError::Runtime("len() requires a list or string".into())),
            },
            "append" => match args.as_slice() {
                [Value::List(list), value] => {
                    list.lock().expect("value lock").push(value.clone());
                    Ok(Value::Unit)
                }
                _ => Err(VmError::Runtime(
                    "append() requires a list and a value".into(),
                )),
            },
            "sleep" => match args.as_slice() {
                [Value::Int(ms)] => {
                    std::thread::sleep(std::time::Duration::from_millis(*ms as u64));
                    Ok(Value::Unit)
                }
                [Value::Float(seconds_ms)] => {
                    std::thread::sleep(std::time::Duration::from_secs_f64(seconds_ms / 1000.0));
                    Ok(Value::Unit)
                }
                _ => Err(VmError::Runtime(
                    "sleep() requires a number in milliseconds".into(),
                )),
            },
            "is_ok" => enum_predicate(args.first(), "Result", "Ok"),
            "is_err" => enum_predicate(args.first(), "Result", "Err"),
            "is_some" => enum_predicate(args.first(), "Option", "Some"),
            "is_none" => enum_predicate(args.first(), "Option", "None"),
            "unwrap" => match args.first() {
                Some(Value::Enum(instance))
                    if (instance.variant == "Ok" || instance.variant == "Some")
                        && instance.args.len() == 1 =>
                {
                    Ok(instance.args[0].clone())
                }
                Some(Value::Enum(instance)) => Err(VmError::Runtime(format!(
                    "cannot unwrap {}::{}",
                    instance.type_name, instance.variant
                ))),
                _ => Err(VmError::Runtime(
                    "unwrap() requires a Result or Option".into(),
                )),
            },
            "unwrap_or" => unwrap_variant(args, "Option", "Some"),
            "unwrap_result_or" => unwrap_variant(args, "Result", "Ok"),
            other => Err(VmError::Runtime(format!("unknown function '{other}'"))),
        }
    }
}

fn enum_predicate(arg: Option<&Value>, type_name: &str, variant: &str) -> EvalResult {
    match arg {
        Some(Value::Enum(instance)) => Ok(Value::Bool(
            instance.variant == variant
                && (instance.type_name == type_name || instance.type_name.is_empty()),
        )),
        _ => Err(VmError::Runtime(format!(
            "{variant} predicate requires a {type_name} value"
        ))),
    }
}

fn unwrap_variant(args: Vec<Value>, type_name: &str, variant: &str) -> EvalResult {
    match args.as_slice() {
        [Value::Enum(instance), fallback]
            if instance.variant != variant && instance.type_name == type_name =>
        {
            Ok(fallback.clone())
        }
        [Value::Enum(instance), _] if instance.variant == variant && instance.args.len() == 1 => {
            Ok(instance.args[0].clone())
        }
        _ => Err(VmError::Runtime(format!(
            "{variant} unwrapper requires a {type_name} and a fallback"
        ))),
    }
}

pub(crate) fn field_get(value: &Value, name: &str) -> EvalResult {
    match value {
        Value::Struct(instance) => instance
            .lock()
            .expect("value lock")
            .fields
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, v)| v.clone())
            .ok_or_else(|| {
                VmError::Runtime(format!(
                    "struct {} has no field '{name}'",
                    instance.lock().expect("value lock").type_name
                ))
            }),
        _ => Err(VmError::Runtime(format!(
            "cannot access field '{name}' on {}",
            display(value)
        ))),
    }
}

pub(crate) fn field_set(value: &Value, name: &str, new_value: Value) -> Result<(), VmError> {
    match value {
        Value::Struct(instance) => {
            let mut borrowed = instance.lock().expect("value lock");
            match borrowed.fields.iter_mut().find(|(field, _)| field == name) {
                Some(slot) => {
                    slot.1 = new_value;
                    Ok(())
                }
                None => Err(VmError::Runtime(format!(
                    "struct {} has no field '{name}'",
                    borrowed.type_name
                ))),
            }
        }
        _ => Err(VmError::Runtime(format!(
            "cannot assign to field '{name}' on {}",
            display(value)
        ))),
    }
}

pub(crate) fn index_get(value: &Value, index: &Value) -> EvalResult {
    let i = match index {
        Value::Int(i) => *i,
        _ => return Err(VmError::Runtime("index must be an int".into())),
    };
    let normalize = |len: i64| -> Result<usize, VmError> {
        let resolved = if i < 0 { len + i } else { i };
        if resolved < 0 || resolved >= len {
            Err(VmError::Runtime(format!(
                "index {i} out of range for length {len}"
            )))
        } else {
            Ok(resolved as usize)
        }
    };
    match value {
        Value::List(list) => {
            let items = list.lock().expect("value lock");
            let idx = normalize(items.len() as i64)?;
            Ok(items[idx].clone())
        }
        Value::Tuple(items) => {
            let idx = normalize(items.len() as i64)?;
            Ok(items[idx].clone())
        }
        Value::Str(text) => {
            let chars: Vec<char> = text.chars().collect();
            let idx = normalize(chars.len() as i64)?;
            Ok(Value::Str(chars[idx].to_string()))
        }
        _ => Err(VmError::Runtime(format!("cannot index {}", display(value)))),
    }
}

pub(crate) fn index_set(value: &Value, index: &Value, new_value: Value) -> Result<(), VmError> {
    let Value::Int(i) = index else {
        return Err(VmError::Runtime("index must be an int".into()));
    };
    match value {
        Value::List(list) => {
            let mut items = list.lock().expect("value lock");
            let len = items.len() as i64;
            let resolved = if *i < 0 { len + *i } else { *i };
            if resolved < 0 || resolved >= len {
                return Err(VmError::Runtime(format!(
                    "index {i} out of range for length {len}"
                )));
            }
            items[resolved as usize] = new_value;
            Ok(())
        }
        _ => Err(VmError::Runtime(format!(
            "cannot assign into {} by index",
            display(value)
        ))),
    }
}

/// Renders a value the way the Python Stage 0 runtime prints it.
pub fn display(value: &Value) -> String {
    match value {
        Value::Int(n) => n.to_string(),
        Value::Float(f) => {
            if f.fract() == 0.0 && f.is_finite() {
                format!("{f:.1}")
            } else {
                f.to_string()
            }
        }
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Str(text) => text.clone(),
        Value::Unit => "()".into(),
        Value::List(list) => {
            let items = list.lock().expect("value lock");
            let inner: Vec<String> = items.iter().map(repr_value).collect();
            format!("[{}]", inner.join(", "))
        }
        Value::Tuple(items) => {
            let inner: Vec<String> = items.iter().map(repr_value).collect();
            format!("({})", inner.join(", "))
        }
        Value::Struct(instance) => {
            let borrowed = instance.lock().expect("value lock");
            let inner: Vec<String> = borrowed
                .fields
                .iter()
                .map(|(name, v)| format!("{name}: {}", display(v)))
                .collect();
            format!("{} {{ {} }}", borrowed.type_name, inner.join(", "))
        }
        Value::Enum(instance) => {
            if instance.args.is_empty() {
                format!("{}::{}", instance.type_name, instance.variant)
            } else {
                let inner: Vec<String> = instance.args.iter().map(repr_value).collect();
                format!(
                    "{}::{}({})",
                    instance.type_name,
                    instance.variant,
                    inner.join(", ")
                )
            }
        }
        Value::Range(start, end) => format!("{start}..{end}"),
        Value::Fn(lp_fn) => format!("<fn {}>", lp_fn.name),
        Value::Builtin(name) => format!("<builtin {name}>"),
        Value::Handle(_) => "<task handle>".into(),
        Value::Iter(_) => "<iterator>".into(),
    }
}

/// Python `repr`-style rendering, used inside enum payloads.
fn repr_value(value: &Value) -> String {
    match value {
        Value::Str(text) => format!("'{text}'"),
        other => display(other),
    }
}

fn expr_kind(expr: &Expr) -> &'static str {
    match expr {
        Expr::Literal(_) => "literals",
        Expr::Var(_) => "variables",
        Expr::Call(_, _) => "calls",
        Expr::MethodCall(_, _, _) => "method calls",
        Expr::Field(_, _) => "field access",
        Expr::Index(_, _) => "indexing",
        Expr::Binary(_, _, _) => "binary operators",
        Expr::Unary(_, _) => "unary operators",
        Expr::Assign(_, _) => "assignment",
        Expr::Cast(_, _) => "casts",
        Expr::If(_, _, _) => "if expressions",
        Expr::Match(_, _) => "match expressions",
        Expr::While(_, _) => "while loops",
        Expr::For(_, _, _) => "for loops",
        Expr::Loop(_) => "loop expressions",
        Expr::Break(_) => "break",
        Expr::Continue => "continue",
        Expr::Return(_) => "return",
        Expr::Block(_) => "blocks",
        Expr::AsyncBlock(_) => "async blocks",
        Expr::Await(_) => "await",
        Expr::Spawn(_) => "spawn",
        Expr::Try(_) => "the ? operator",
        Expr::Range(_, _) => "ranges",
        Expr::Nursery(_) => "nurseries",
        Expr::UnsafeBlock(_) => "unsafe blocks",
        Expr::ComptimeBlock(_) => "comptime blocks",
        Expr::StructLit { .. } => "struct literals",
        Expr::ArrayLit(_) => "list literals",
        Expr::TupleLit(_) => "tuple literals",
        Expr::Closure { .. } => "closures",
    }
}

fn type_path_name(ty: &ast::Type) -> String {
    match ty {
        ast::Type::Path(path) => path.segments.join("::"),
        ast::Type::Group(inner) => type_path_name(inner),
        _ => String::new(),
    }
}

fn item_kind(item: &Item) -> &'static str {
    match item {
        Item::Fn(_) => "functions",
        Item::Struct(_) => "structs",
        Item::Enum(_) => "enums",
        Item::Trait(_) => "traits",
        Item::Impl(_) => "impl blocks",
        Item::Const(_) => "consts",
        Item::TypeAlias(_) => "type aliases",
        Item::Use(_) | Item::Mod(_) => "imports",
        Item::ExternBlock(_) => "extern blocks",
        Item::ComptimeBlock(_) => "comptime blocks",
    }
}
