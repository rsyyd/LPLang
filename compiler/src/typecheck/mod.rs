//! AST type checker for the Stage 0 subset.
//!
//! Mirrors `compiler/typechecker.py`: two passes collect structs, enums, and
//! function signatures, then bodies are checked with lexical scopes. Unknown
//! types stay permissive — the checker reports what it can prove wrong and
//! skips what it cannot infer, matching the Python implementation.

use std::collections::HashMap;

use crate::ast::{self, AstNode, BinOp, Expr, Item, Pattern, Stmt, Type, UnOp};
use crate::diagnostics::DiagnosticBag;

const PRIMITIVES: [&str; 6] = ["int", "float", "string", "bool", "list", "tuple"];

#[derive(Clone)]
struct StructInfo {
    fields: Vec<(String, String)>,
    type_params: Vec<String>,
}

type EnumInfo = Vec<(String, Vec<String>)>;

#[derive(Clone)]
struct FnSig {
    params: Vec<(String, Option<String>)>,
    ret: Option<String>,
    type_params: Vec<String>,
}

struct ScopeVar {
    type_name: Option<String>,
    mutable: bool,
}

pub struct TypeChecker {
    diagnostics: DiagnosticBag,
    structs: HashMap<String, StructInfo>,
    enums: HashMap<String, EnumInfo>,
    functions: HashMap<String, FnSig>,
    scopes: Vec<HashMap<String, ScopeVar>>,
    current_ret: Option<String>,
}

impl TypeChecker {
    pub fn new() -> Self {
        Self {
            diagnostics: DiagnosticBag::new(),
            structs: HashMap::new(),
            enums: HashMap::new(),
            functions: HashMap::new(),
            scopes: vec![HashMap::new()],
            current_ret: None,
        }
    }

    pub fn has_errors(&self) -> bool {
        self.diagnostics.has_errors()
    }

    pub fn into_diagnostics(self) -> DiagnosticBag {
        self.diagnostics
    }

    fn error(&mut self, message: impl Into<String>) {
        self.diagnostics.error_plain(message);
    }

    fn is_valid_type(&self, name: &str) -> bool {
        PRIMITIVES.contains(&name)
            || self.structs.contains_key(name)
            || self.enums.contains_key(name)
    }

    // -- registration --

    pub fn check_program(&mut self, items: &[AstNode<Item>]) {
        for node in items {
            match &node.node {
                Item::Struct(declaration) => self.register_struct(declaration),
                Item::Enum(declaration) => self.register_enum(declaration),
                _ => {}
            }
        }
        for node in items {
            if let Item::Fn(function) = &node.node {
                self.register_fn(function);
            }
        }
        for node in items {
            match &node.node {
                Item::Fn(function) => {
                    let params: Vec<(String, Option<String>)> = self
                        .functions
                        .get(&function.name)
                        .map(|sig| sig.params.clone())
                        .unwrap_or_default();
                    self.current_ret = self
                        .functions
                        .get(&function.name)
                        .and_then(|s| s.ret.clone());
                    self.scopes.push(HashMap::new());
                    for (param, param_type) in params {
                        self.declare(&param, param_type, false);
                    }
                    self.check_body(&function.body.stmts);
                    self.scopes.pop();
                    self.current_ret = None;
                }
                other => self.check_item(other),
            }
        }
    }

    fn register_struct(&mut self, declaration: &ast::StructItem) {
        if self.structs.contains_key(&declaration.name)
            || self.enums.contains_key(&declaration.name)
            || PRIMITIVES.contains(&declaration.name.as_str())
        {
            self.error(format!("duplicate type definition '{}'", declaration.name));
            return;
        }
        let type_params: Vec<String> = declaration
            .generics
            .iter()
            .map(|g| g.name.clone())
            .collect();
        let mut fields = Vec::new();
        for field in &declaration.fields {
            let type_name = type_to_string(&field.ty);
            if !self.is_valid_type(&type_name) && !type_params.contains(&type_name) {
                self.error(format!(
                    "unknown type '{type_name}' for field '{}' in struct '{}'",
                    field.name, declaration.name
                ));
            }
            fields.push((field.name.clone(), type_name));
        }
        self.structs.insert(
            declaration.name.clone(),
            StructInfo {
                fields,
                type_params,
            },
        );
    }

    fn register_enum(&mut self, declaration: &ast::EnumItem) {
        if self.structs.contains_key(&declaration.name)
            || self.enums.contains_key(&declaration.name)
            || PRIMITIVES.contains(&declaration.name.as_str())
        {
            self.error(format!("duplicate type definition '{}'", declaration.name));
            return;
        }
        let mut variants = Vec::new();
        for variant in &declaration.variants {
            for arg in &variant.args {
                let type_name = type_to_string(arg);
                if !self.is_valid_type(&type_name) {
                    self.error(format!(
                        "unknown payload type '{type_name}' in enum '{}'",
                        declaration.name
                    ));
                }
            }
            variants.push((
                variant.name.clone(),
                variant.args.iter().map(type_to_string).collect(),
            ));
        }
        self.enums.insert(declaration.name.clone(), variants);
    }

    fn register_fn(&mut self, function: &ast::FnItem) {
        let type_params: Vec<String> = function.generics.iter().map(|g| g.name.clone()).collect();
        let mut params = Vec::new();
        for param in &function.sig.params {
            let type_name = type_to_string(&param.ty);
            if !self.is_valid_type(&type_name) && !type_params.contains(&type_name) {
                self.error(format!(
                    "unknown type '{type_name}' for parameter '{}'",
                    param.name
                ));
                params.push((param.name.clone(), None));
            } else {
                params.push((param.name.clone(), Some(type_name)));
            }
        }
        let ret = match &function.sig.ret_ty {
            Some(type_expr) => {
                let type_name = type_to_string(type_expr);
                if !self.is_valid_type(&type_name) && !type_params.contains(&type_name) {
                    self.error(format!(
                        "unknown return type '{type_name}' for function '{}'",
                        function.name
                    ));
                    None
                } else {
                    Some(type_name)
                }
            }
            None => None,
        };
        self.functions.insert(
            function.name.clone(),
            FnSig {
                params,
                ret,
                type_params,
            },
        );
    }

    // -- statements --

    fn check_item(&mut self, item: &Item) {
        if let Item::Fn(function) = item {
            // Nested functions register but their bodies keep their own return type.
            let ret = self.infer_fn_ret(function);
            self.current_ret = ret;
            self.check_body(&function.body.stmts);
            self.current_ret = None;
        }
    }

    fn infer_fn_ret(&self, function: &ast::FnItem) -> Option<String> {
        self.functions
            .get(&function.name)
            .and_then(|sig| sig.ret.clone())
    }

    fn check_body(&mut self, stmts: &[Stmt]) {
        self.scopes.push(HashMap::new());
        for stmt in stmts {
            self.check_stmt(stmt);
        }
        self.scopes.pop();
    }

    fn check_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Empty => {}
            Stmt::Item(item) => self.check_item(item),
            Stmt::Let {
                pattern,
                ty,
                value,
                mutable,
            } => {
                let value_type = self.check_expr(value);
                let declared = ty.as_ref().map(type_to_string);
                if let Some(declared) = &declared {
                    if !self.is_valid_type(declared) {
                        self.error(format!(
                            "unknown type '{declared}' for variable declaration"
                        ));
                    } else if let Some(inferred) = &value_type {
                        if inferred != declared {
                            let name = match pattern {
                                Pattern::Var(name) => format!(" '{name}'"),
                                _ => String::new(),
                            };
                            self.error(format!(
                                "cannot initialize '{declared}' variable{name} with '{inferred}' value"
                            ));
                        }
                    }
                }
                let bound = declared.or(value_type);
                self.bind_pattern(pattern, bound, *mutable);
            }
            Stmt::Expr(expr) => {
                self.check_expr(expr);
            }
        }
    }

    fn bind_pattern(&mut self, pattern: &Pattern, type_name: Option<String>, mutable: bool) {
        match pattern {
            Pattern::Var(name) => {
                self.declare(name, type_name, mutable);
            }
            Pattern::Tuple(patterns) => {
                for inner in patterns {
                    self.bind_pattern(inner, None, mutable);
                }
            }
            Pattern::Binding { name, pattern } => {
                self.declare(name, type_name.clone(), mutable);
                self.bind_pattern(pattern, type_name, mutable);
            }
            Pattern::Constructor { args, .. } => {
                for arg in args {
                    self.bind_pattern(arg, None, mutable);
                }
            }
            Pattern::Array(patterns) => {
                for inner in patterns {
                    self.bind_pattern(inner, None, mutable);
                }
            }
            _ => {}
        }
    }

    fn declare(&mut self, name: &str, type_name: Option<String>, mutable: bool) {
        let scope = self.scopes.last_mut().expect("scope stack is never empty");
        scope.insert(name.to_string(), ScopeVar { type_name, mutable });
    }

    fn lookup(&self, name: &str) -> Option<(Option<String>, bool)> {
        for scope in self.scopes.iter().rev() {
            if let Some(var) = scope.get(name) {
                return Some((var.type_name.clone(), var.mutable));
            }
        }
        None
    }

    fn check_block(&mut self, block: &ast::BlockExpr) {
        self.scopes.push(HashMap::new());
        for stmt in &block.stmts {
            self.check_stmt(stmt);
        }
        self.scopes.pop();
    }
}

fn type_to_string(ty: &Type) -> String {
    match ty {
        Type::Path(path) => path.segments.join("::"),
        Type::Group(inner) => type_to_string(inner),
        Type::Tuple(parts) => {
            let _ = parts;
            "tuple".to_string()
        }
        Type::Array(inner, _) => type_to_string(inner),
        _ => "unknown".to_string(),
    }
}

type Inferred = Option<String>;

impl TypeChecker {
    fn check_expr(&mut self, expr: &Expr) -> Inferred {
        match expr {
            Expr::Literal(literal) => Some(match literal {
                ast::Literal::Int(_) => "int".to_string(),
                ast::Literal::Float(_) => "float".to_string(),
                ast::Literal::Str(_) => "string".to_string(),
                ast::Literal::Char(_) => "string".to_string(),
                ast::Literal::Bool(_) => "bool".to_string(),
                ast::Literal::Underscore => return None,
            }),
            Expr::Var(name) => {
                if name.contains("::") {
                    let (enum_name, variant) = name.split_once("::").expect("checked above");
                    if self
                        .enums
                        .get(enum_name)
                        .is_some_and(|variants| variants.iter().any(|(v, _)| v == variant))
                    {
                        return Some(enum_name.to_string());
                    }
                    return None;
                }
                match self.lookup(name) {
                    Some((type_name, _)) => type_name,
                    None => {
                        self.error(format!("undefined variable or enum variant '{name}'"));
                        None
                    }
                }
            }
            Expr::TupleLit(elements) => {
                for element in elements {
                    self.check_expr(element);
                }
                Some("tuple".to_string())
            }
            Expr::ArrayLit(elements) => {
                for element in elements {
                    self.check_expr(element);
                }
                Some("list".to_string())
            }
            Expr::StructLit { path, fields } => {
                let type_name = path.segments.join("::");
                let Some(info) = self.structs.get(&type_name).cloned() else {
                    self.error(format!("unknown struct type '{type_name}'"));
                    for field in fields {
                        self.check_expr(&field.value);
                    }
                    return None;
                };
                let mut provided = Vec::new();
                for field in fields {
                    let value_type = self.check_expr(&field.value);
                    provided.push(field.name.clone());
                    match info.fields.iter().find(|(name, _)| name == &field.name) {
                        None => self.error(format!(
                            "struct '{type_name}' has no field named '{}'",
                            field.name
                        )),
                        Some((_, expected)) if !info.type_params.contains(expected) => {
                            if let Some(value_type) = &value_type {
                                if value_type != expected {
                                    self.error(format!(
                                        "field '{}' of '{type_name}': expected '{expected}', got '{value_type}'",
                                        field.name
                                    ));
                                }
                            }
                        }
                        Some(_) => {}
                    }
                }
                for (name, _) in &info.fields {
                    if !provided.contains(name) {
                        self.error(format!(
                            "missing field '{name}' in literal for '{type_name}'"
                        ));
                    }
                }
                Some(type_name)
            }
            Expr::Field(base, name) => {
                let object_type = self.check_expr(base);
                let Some(object_type) = object_type else {
                    return None;
                };
                let Some(info) = self.structs.get(&object_type) else {
                    self.error(format!(
                        "cannot access field on non-struct type '{object_type}'"
                    ));
                    return None;
                };
                match info.fields.iter().find(|(field, _)| field == name) {
                    Some((_, field_type)) => Some(field_type.clone()),
                    None => {
                        self.error(format!(
                            "struct '{object_type}' has no field named '{name}'"
                        ));
                        None
                    }
                }
            }
            Expr::Index(base, index) => {
                let base_type = self.check_expr(base);
                let index_type = self.check_expr(index);
                if let Some(index_type) = index_type {
                    if index_type != "int" {
                        self.error(format!("index must be int, got '{index_type}'"));
                    }
                }
                match base_type.as_deref() {
                    Some("list") | Some("tuple") | Some("string") | None => None,
                    Some(other) => {
                        self.error(format!("cannot index type '{other}'"));
                        None
                    }
                }
            }
            Expr::Binary(op, left, right) => self.check_binary(*op, left, right),
            Expr::Unary(op, operand) => {
                let operand_type = self.check_expr(operand);
                match op {
                    UnOp::Not => {
                        if let Some(t) = &operand_type {
                            if t != "bool" {
                                self.error(format!(
                                    "operator '!' requires a bool operand, got '{t}'"
                                ));
                            }
                        }
                        Some("bool".to_string())
                    }
                    UnOp::Neg => {
                        if let Some(t) = &operand_type {
                            if t != "int" && t != "float" {
                                self.error(format!("unary '-' requires a number, got '{t}'"));
                            }
                        }
                        operand_type
                    }
                    _ => None,
                }
            }
            Expr::Assign(target, value) => self.check_assign(target, value),
            Expr::Try(operand) => {
                let operand_type = self.check_expr(operand);
                if let Some(t) = &operand_type {
                    if t != "Result" && t != "Option" {
                        self.error(format!(
                            "operator '?' can only be used on Result or Option, got '{t}'"
                        ));
                    }
                }
                None
            }
            Expr::If(cond, then_body, else_body) => {
                self.check_condition(cond, "if");
                self.check_block(then_body);
                if let Some(else_body) = else_body {
                    self.check_block(else_body);
                }
                None
            }
            Expr::Match(scrutinee, arms) => {
                self.check_expr(scrutinee);
                for arm in arms {
                    self.scopes.push(HashMap::new());
                    self.bind_pattern(&arm.pattern, None, true);
                    if let Some(guard) = &arm.guard {
                        if let Some(t) = self.check_expr(guard) {
                            if t != "bool" {
                                self.error("match guard must be bool".to_string());
                            }
                        }
                    }
                    self.check_expr(&arm.body);
                    self.scopes.pop();
                }
                None
            }
            Expr::Block(block) => {
                self.check_block(block);
                None
            }
            Expr::Call(callee, args) => self.check_call(callee, args),
            Expr::While(cond, body) => {
                self.check_condition(cond, "while");
                self.check_block(body);
                None
            }
            Expr::For(pattern, iterable, body) => {
                let element_type = match self.check_expr(iterable).as_deref() {
                    Some("range") => Some("int".to_string()),
                    _ => None,
                };
                self.scopes.push(HashMap::new());
                self.bind_pattern(pattern, element_type, true);
                self.check_block(body);
                self.scopes.pop();
                None
            }
            Expr::Loop(body) => {
                self.check_block(body);
                None
            }
            Expr::Break(_) | Expr::Continue => None,
            Expr::Return(value) => {
                let value_type = match value {
                    Some(inner) => self.check_expr(inner),
                    None => Some("unit".to_string()),
                };
                if let (Some(expected), Some(actual)) = (&self.current_ret, &value_type) {
                    if expected != actual {
                        self.error(format!(
                            "return type mismatch: expected '{expected}', got '{actual}'"
                        ));
                    }
                }
                None
            }
            Expr::AsyncBlock(block) => {
                self.check_block(block);
                None
            }
            Expr::Await(operand) | Expr::Spawn(operand) => {
                self.check_expr(operand);
                None
            }
            Expr::Range(start, end) => {
                self.check_expr(start);
                self.check_expr(end);
                Some("range".to_string())
            }
            Expr::Nursery(stmts) | Expr::UnsafeBlock(stmts) | Expr::ComptimeBlock(stmts) => {
                self.scopes.push(HashMap::new());
                for stmt in stmts {
                    self.check_stmt(stmt);
                }
                self.scopes.pop();
                None
            }
            Expr::MethodCall(_, _, args) => {
                for arg in args {
                    self.check_expr(arg);
                }
                None
            }
            Expr::Cast(operand, ty) => {
                self.check_expr(operand);
                Some(type_to_string(ty))
            }
            Expr::Closure { params, body, .. } => {
                self.scopes.push(HashMap::new());
                for param in params {
                    self.declare(&param.name, None, false);
                }
                match body.as_ref() {
                    Expr::Block(block) => self.check_block(block),
                    other => {
                        self.check_expr(other);
                    }
                }
                self.scopes.pop();
                None
            }
        }
    }

    fn check_condition(&mut self, cond: &Expr, keyword: &str) {
        if let Some(t) = self.check_expr(cond) {
            if t != "bool" {
                self.error(format!("{keyword} condition must be bool, got '{t}'"));
            }
        }
    }

    fn check_assign(&mut self, target: &Expr, value: &Expr) -> Inferred {
        let value_type = self.check_expr(value);
        match target {
            Expr::Var(name) => {
                let Some((var_type, mutable)) = self.lookup(name) else {
                    self.error(format!("undefined variable '{name}'"));
                    return None;
                };
                if !mutable {
                    self.error(format!("cannot reassign immutable variable '{name}'"));
                }
                if let (Some(var_type), Some(value_type)) = (&var_type, &value_type) {
                    if var_type != value_type {
                        self.error(format!(
                            "cannot assign '{value_type}' to '{var_type}' variable '{name}'"
                        ));
                    }
                }
                var_type
            }
            Expr::Index(base, index) => {
                self.check_expr(base);
                if let Some(t) = self.check_expr(index) {
                    if t != "int" {
                        self.error(format!("index must be int, got '{t}'"));
                    }
                }
                None
            }
            Expr::Field(base, _) => {
                self.check_expr(base);
                None
            }
            _ => {
                self.error("invalid assignment target".to_string());
                None
            }
        }
    }

    fn check_binary(&mut self, op: BinOp, left: &Expr, right: &Expr) -> Inferred {
        if matches!(op, BinOp::And | BinOp::Or) {
            let side = |checker: &mut Self, expr: &Expr, which: &str| -> Inferred {
                let t = checker.check_expr(expr);
                if let Some(t) = &t {
                    if t != "bool" {
                        checker.error(format!("'{op:?}' requires bool operands, {which} is '{t}'"));
                    }
                }
                t
            };
            side(self, left, "left");
            side(self, right, "right");
            return Some("bool".to_string());
        }

        let left_type = self.check_expr(left);
        let right_type = self.check_expr(right);
        match op {
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                Some("bool".to_string())
            }
            BinOp::Add => match (&left_type, &right_type) {
                (Some(a), Some(b)) if a == b && (a == "string" || a == "list") => Some(a.clone()),
                (Some(a), Some(b)) if a == "int" && b == "int" => Some("int".to_string()),
                (Some(a), Some(b)) if a == "float" || b == "float" => {
                    if a == "int" || a == "float" {
                        if b == "int" || b == "float" {
                            return Some("float".to_string());
                        }
                    }
                    self.error(format!("cannot apply '+' to '{a}' and '{b}'"));
                    None
                }
                _ => None,
            },
            BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => match (&left_type, &right_type) {
                (Some(a), Some(b)) if a == "int" && b == "int" => Some("int".to_string()),
                (Some(a), Some(b)) => {
                    let numeric = |t: &str| t == "int" || t == "float";
                    if numeric(a) && numeric(b) {
                        Some("float".to_string())
                    } else {
                        self.error(format!(
                            "operator '{op:?}' requires numeric operands, got '{a}' and '{b}'"
                        ));
                        None
                    }
                }
                _ => None,
            },
            _ => None,
        }
    }

    fn check_call(&mut self, callee: &Expr, args: &[Expr]) -> Inferred {
        let name = match callee {
            Expr::Var(name) => name.clone(),
            other => {
                self.check_expr(other);
                for arg in args {
                    self.check_expr(arg);
                }
                return None;
            }
        };

        // Enum variant constructors: EnumName::VariantName(payload...).
        if let Some((enum_name, variant)) = name.split_once("::") {
            let payloads = self
                .enums
                .get(enum_name)
                .and_then(|variants| variants.iter().find(|(v, _)| v == variant))
                .map(|(_, payloads)| payloads.clone());
            if let Some(payloads) = payloads {
                if args.len() != payloads.len() {
                    self.error(format!(
                        "enum constructor '{name}' expects {} argument(s), got {}",
                        payloads.len(),
                        args.len()
                    ));
                }
                for (i, (arg, expected)) in args.iter().zip(payloads.iter()).enumerate() {
                    if let Some(actual) = self.check_expr(arg) {
                        if &actual != expected {
                            self.error(format!(
                                "argument {} of '{name}': expected '{expected}', got '{actual}'",
                                i + 1
                            ));
                        }
                    }
                }
                return Some(enum_name.to_string());
            }
            for arg in args {
                self.check_expr(arg);
            }
            return None;
        }

        // Builtins.
        match name.as_str() {
            "print" | "println" => {
                for arg in args {
                    self.check_expr(arg);
                }
                return None;
            }
            "assert" => {
                if args.is_empty() || args.len() > 2 {
                    self.error("assert() expects a condition and an optional message".to_string());
                }
                if let Some(cond) = args.first() {
                    if let Some(t) = self.check_expr(cond) {
                        if t != "bool" {
                            self.error(format!("assert condition must be bool, got '{t}'"));
                        }
                    }
                }
                if let Some(message) = args.get(1) {
                    if let Some(t) = self.check_expr(message) {
                        if t != "string" {
                            self.error("assert message must be a string".to_string());
                        }
                    }
                }
                return Some("bool".to_string());
            }
            "len" => {
                if args.len() != 1 {
                    self.error("len() expects exactly one argument".to_string());
                }
                if let Some(arg) = args.first() {
                    if let Some(t) = self.check_expr(arg) {
                        if t != "list" && t != "string" && t != "tuple" {
                            self.error(format!("len() requires a list or string, got '{t}'"));
                        }
                    }
                }
                return Some("int".to_string());
            }
            "append" => {
                if let Some(arg) = args.first() {
                    if let Some(t) = self.check_expr(arg) {
                        if t != "list" {
                            self.error(format!("append() requires a list, got '{t}'"));
                        }
                    }
                }
                for arg in args.iter().skip(1) {
                    self.check_expr(arg);
                }
                return None;
            }
            "sleep" => {
                for arg in args {
                    if let Some(t) = self.check_expr(arg) {
                        if t != "int" && t != "float" {
                            self.error(format!("sleep() requires a number, got '{t}'"));
                        }
                    }
                }
                return None;
            }
            "is_ok" | "is_err" => {
                self.check_enum_predicate(args, "Result", &name);
                return Some("bool".to_string());
            }
            "is_some" | "is_none" => {
                self.check_enum_predicate(args, "Option", &name);
                return Some("bool".to_string());
            }
            "unwrap" | "unwrap_or" | "unwrap_result_or" => {
                for arg in args {
                    self.check_expr(arg);
                }
                return None;
            }
            _ => {}
        }

        let Some(sig) = self.functions.get(&name).cloned() else {
            // A variable holding a callable value (e.g. a closure) is allowed;
            // its result type is unknown under gradual typing.
            if self.lookup(&name).is_none() {
                self.error(format!("call to undefined function '{name}'"));
            }
            for arg in args {
                self.check_expr(arg);
            }
            return None;
        };

        if args.len() != sig.params.len() {
            self.error(format!(
                "function '{name}' expects {} argument(s), got {}",
                sig.params.len(),
                args.len()
            ));
        }

        // Substitute generic parameters from the arguments, like the Python checker.
        let mut type_map: HashMap<String, String> = HashMap::new();
        for ((_, param_type), arg) in sig.params.iter().zip(args.iter()) {
            let actual = self.check_expr(arg);
            let Some(param_type) = param_type else {
                continue;
            };
            if !self.is_valid_type(param_type) && sig.type_params.contains(param_type) {
                if let Some(actual) = &actual {
                    type_map.insert(param_type.clone(), actual.clone());
                }
            } else if let Some(actual) = &actual {
                if actual.as_str() != param_type {
                    self.error(format!(
                        "argument mismatch: expected type '{param_type}', got '{actual}'"
                    ));
                }
            }
        }
        sig.ret
            .map(|ret| type_map.get(&ret).cloned().unwrap_or(ret))
    }

    fn check_enum_predicate(&mut self, args: &[Expr], expected: &str, callee: &str) {
        if let Some(arg) = args.first() {
            if let Some(t) = self.check_expr(arg) {
                if t != expected {
                    self.error(format!("{callee}() requires a {expected}, got '{t}'"));
                }
            }
        }
        for arg in args.iter().skip(1) {
            self.check_expr(arg);
        }
    }
}
