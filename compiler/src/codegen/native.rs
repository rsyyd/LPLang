//! Native C code generator for the Stage 0 subset.
//!
//! Mirrors the Python `compiler/codegen_c.py` subset: integers, floats,
//! bools, strings, arithmetic and comparisons, `if`/`else`, `while`,
//! functions with recursion, and `println`/`print`/`assert`. Anything outside
//! the subset is reported as a `CodegenError` instead of being silently
//! miscompiled.

use std::collections::HashMap;
use std::fmt;

use crate::ast::{self, AstNode, BinOp, Expr, Item, Stmt, UnOp};

#[derive(Debug)]
pub struct CodegenError {
    pub message: String,
}

impl fmt::Display for CodegenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CodegenError: {}", self.message)
    }
}

impl std::error::Error for CodegenError {}

fn err<T>(message: impl Into<String>) -> Result<T, CodegenError> {
    Err(CodegenError {
        message: message.into(),
    })
}

fn ctype_of(type_name: &str) -> Option<&'static str> {
    match type_name {
        "int" => Some("int"),
        "float" => Some("double"),
        "bool" => Some("bool"),
        "string" => Some("const char*"),
        _ => None,
    }
}

const C_KEYWORDS: [&str; 45] = [
    "auto",
    "break",
    "case",
    "char",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extern",
    "float",
    "for",
    "goto",
    "if",
    "inline",
    "int",
    "long",
    "register",
    "restrict",
    "return",
    "short",
    "signed",
    "sizeof",
    "static",
    "struct",
    "switch",
    "typedef",
    "union",
    "unsigned",
    "void",
    "volatile",
    "while",
    "_Alignas",
    "_Alignof",
    "_Atomic",
    "_Bool",
    "_Complex",
    "_Generic",
    "_Imaginary",
    "_Noreturn",
    "_Static_assert",
    "_Thread_local",
    "main",
];

fn mangle_fn(name: &str) -> String {
    if C_KEYWORDS.contains(&name) {
        format!("lplang_{name}")
    } else {
        name.to_string()
    }
}

fn c_string_literal(text: &str) -> String {
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '%' => out.push_str("%%"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

pub fn generate(items: &[AstNode<Item>]) -> Result<String, CodegenError> {
    let mut functions: Vec<&ast::FnItem> = Vec::new();
    let mut script: &[Stmt] = &[];
    for node in items {
        match &node.node {
            Item::Fn(function) if function.name == "__top_level" => {
                script = &function.body.stmts;
            }
            Item::Fn(function) => functions.push(function),
            Item::Use(_) => return err("imports are not supported by the native backend yet"),
            other => {
                let _ = other;
                return err("top-level declarations are not supported by the native backend yet");
            }
        }
    }

    let mut codegen = Generator {
        lines: Vec::new(),
        indent: 0,
        fn_rets: HashMap::new(),
        var_types: HashMap::new(),
        current_ret: None,
    };
    for function in &functions {
        let ret = match &function.sig.ret_ty {
            Some(ty) => {
                let name = type_to_string(ty);
                ctype_of(&name)
                    .ok_or_else(|| CodegenError {
                        message: format!(
                            "return type '{name}' is not supported by the native backend yet"
                        ),
                    })?
                    .to_string()
            }
            None => "void".to_string(),
        };
        codegen.fn_rets.insert(function.name.clone(), ret);
    }

    codegen.emit_raw("#include <stdio.h>");
    codegen.emit_raw("#include <stdbool.h>");
    codegen.emit_raw("#include <stdlib.h>");
    codegen.emit_raw("");
    // Same recursion limit as the interpreters; prevents native stack overflow.
    codegen.emit_raw("static long lp_depth = 0;");
    codegen.emit_raw("#define LP_ENTER() do { if (++lp_depth > 1000) { fprintf(stderr, \"maximum recursion depth exceeded\\n\"); exit(1); } } while (0)");
    codegen.emit_raw("");
    for function in &functions {
        let header = codegen.signature(function)?;
        codegen.emit_raw(format!("{header};"));
    }
    if !functions.is_empty() {
        codegen.emit_raw("");
    }

    codegen.emit_raw("int main(void) {");
    codegen.indent = 1;
    for stmt in script {
        codegen.gen_stmt(stmt)?;
    }
    codegen.emit("return 0;");
    codegen.indent = 0;
    codegen.emit_raw("}");
    codegen.emit_raw("");

    for function in &functions {
        codegen.gen_fn(function)?;
    }

    Ok(codegen.lines.join("\n") + "\n")
}

fn type_to_string(ty: &ast::Type) -> String {
    match ty {
        ast::Type::Path(path) => path.segments.join("::"),
        ast::Type::Group(inner) => type_to_string(inner),
        ast::Type::Tuple(_) => "tuple".to_string(),
        ast::Type::Array(inner, _) => type_to_string(inner),
        _ => "unknown".to_string(),
    }
}

struct Generator {
    lines: Vec<String>,
    indent: usize,
    fn_rets: HashMap<String, String>,
    var_types: HashMap<String, String>,
    current_ret: Option<String>,
}

impl Generator {
    fn emit_raw(&mut self, line: impl Into<String>) {
        self.lines.push(line.into());
    }

    fn emit(&mut self, line: impl Into<String>) {
        let pad = "    ".repeat(self.indent);
        self.lines.push(format!("{pad}{}", line.into()));
    }

    fn signature(&mut self, function: &ast::FnItem) -> Result<String, CodegenError> {
        let ret = self
            .fn_rets
            .get(&function.name)
            .cloned()
            .unwrap_or_else(|| "void".to_string());
        let mut params = Vec::new();
        for param in &function.sig.params {
            let type_name = type_to_string(&param.ty);
            let ctype = ctype_of(&type_name).ok_or_else(|| CodegenError {
                message: format!(
                    "parameter type '{type_name}' is not supported by the native backend yet"
                ),
            })?;
            params.push(format!("{ctype} {}", param.name));
        }
        if params.is_empty() {
            params.push("void".to_string());
        }
        Ok(format!(
            "{ret} {}({})",
            mangle_fn(&function.name),
            params.join(", ")
        ))
    }

    fn gen_fn(&mut self, function: &ast::FnItem) -> Result<(), CodegenError> {
        let header = self.signature(function)?;
        self.emit_raw(format!("{header} {{"));
        self.current_ret = self.fn_rets.get(&function.name).cloned();
        self.indent += 1;
        self.emit("LP_ENTER();");
        let outer = self.var_types.clone();
        self.var_types = HashMap::new();
        for param in &function.sig.params {
            self.var_types
                .insert(param.name.clone(), type_to_string(&param.ty));
        }
        for stmt in &function.body.stmts {
            self.gen_stmt(stmt)?;
        }
        self.emit("lp_depth--;");
        self.var_types = outer;
        self.indent -= 1;
        self.current_ret = None;
        self.emit_raw("}");
        self.emit_raw("");
        Ok(())
    }

    fn gen_stmt(&mut self, stmt: &Stmt) -> Result<(), CodegenError> {
        match stmt {
            Stmt::Empty => {}
            Stmt::Item(_) => {
                return err("nested declarations are not supported by the native backend yet");
            }
            Stmt::Let {
                pattern, ty, value, ..
            } => {
                let name = match pattern {
                    ast::Pattern::Var(name) => name.clone(),
                    _ => return err("destructuring is not supported by the native backend yet"),
                };
                let type_name = match ty {
                    Some(type_expr) => type_to_string(type_expr),
                    None => self.infer_type(value).unwrap_or_else(|| "int".to_string()),
                };
                let ctype = ctype_of(&type_name).ok_or_else(|| CodegenError {
                    message: format!(
                        "variable type '{type_name}' is not supported by the native backend yet"
                    ),
                })?;
                let value_expr = self.gen_expr(value)?;
                self.emit(format!("{ctype} {name} = {value_expr};"));
                self.var_types.insert(name, type_name);
            }
            Stmt::Expr(expr) => match expr {
                Expr::If(cond, then_body, else_body) => {
                    let cond_expr = self.gen_expr(cond)?;
                    self.emit(format!("if ({cond_expr}) {{"));
                    self.indent += 1;
                    for inner in &then_body.stmts {
                        self.gen_stmt(inner)?;
                    }
                    self.indent -= 1;
                    match else_body {
                        Some(else_body) => {
                            self.emit("} else {");
                            self.indent += 1;
                            for inner in &else_body.stmts {
                                self.gen_stmt(inner)?;
                            }
                            self.indent -= 1;
                            self.emit("}");
                        }
                        None => self.emit("}"),
                    }
                }
                Expr::While(cond, body) => {
                    let cond_expr = self.gen_expr(cond)?;
                    self.emit(format!("while ({cond_expr}) {{"));
                    self.indent += 1;
                    for inner in &body.stmts {
                        self.gen_stmt(inner)?;
                    }
                    self.indent -= 1;
                    self.emit("}");
                }
                Expr::Return(value) => {
                    if self.current_ret.as_deref() == Some("void") {
                        if value.is_some() {
                            return err(
                                "cannot return a value from a void function in the native backend",
                            );
                        }
                        self.emit("lp_depth--;");
                        self.emit("return;");
                    } else {
                        let expr = match value {
                            Some(inner) => self.gen_expr(inner)?,
                            None => "0".to_string(),
                        };
                        // The return value is computed before the depth is
                        // decremented, so recursive calls still count.
                        let ctype = self.current_ret.clone().unwrap_or_else(|| "int".into());
                        self.emit(format!("{ctype} lp_ret = {expr};"));
                        self.emit("lp_depth--;");
                        self.emit("return lp_ret;");
                    }
                }
                Expr::Assign(target, value) => {
                    let name = match target.as_ref() {
                        Expr::Var(name) => name.clone(),
                        _ => {
                            return err(
                                "index/field assignment is not supported by the native backend yet",
                            );
                        }
                    };
                    let value_expr = self.gen_expr(value)?;
                    self.emit(format!("{name} = {value_expr};"));
                }
                Expr::Break(_) => self.emit("break;"),
                Expr::Continue => self.emit("continue;"),
                Expr::Call(callee, args) if matches!(callee.as_ref(), Expr::Var(name) if name == "assert") =>
                {
                    let (cond, message) = match args.as_slice() {
                        [cond] => (self.gen_expr(cond)?, "Assertion failed".to_string()),
                        [cond, message] => {
                            let text = match message {
                                Expr::Literal(ast::Literal::Str(text)) => text.clone(),
                                other => self.gen_expr(other)?,
                            };
                            (self.gen_expr(cond)?, text)
                        }
                        _ => return err("assert() expects a condition and an optional message"),
                    };
                    let escaped = message
                        .replace('\\', "\\\\")
                        .replace('"', "\\\"")
                        .replace('\n', "\\n")
                        .replace('%', "%%");
                    self.emit(format!("if (!({cond})) {{"));
                    self.emit(format!(
                        "    fprintf(stderr, \"assert failed: {escaped}\\n\");"
                    ));
                    self.emit("    exit(1);");
                    self.emit("}");
                }
                other => {
                    let expr = self.gen_expr(other)?;
                    for line in format!("{expr};").split('\n') {
                        self.emit(line);
                    }
                }
            },
        }
        Ok(())
    }

    fn gen_expr(&mut self, expr: &Expr) -> Result<String, CodegenError> {
        match expr {
            Expr::Literal(literal) => Ok(match literal {
                ast::Literal::Int(n) => n.to_string(),
                ast::Literal::Float(f) => {
                    if f.fract() == 0.0 && f.is_finite() {
                        format!("{f:.1}")
                    } else {
                        f.to_string()
                    }
                }
                ast::Literal::Str(text) => c_string_literal(text),
                ast::Literal::Bool(b) => if *b { "true" } else { "false" }.to_string(),
                ast::Literal::Char(c) => format!("'{}'", c.escape_default()),
                ast::Literal::Underscore => "0".to_string(),
            }),
            Expr::Var(name) => Ok(name.clone()),
            Expr::Binary(op, left, right) => {
                let op_text = match op {
                    BinOp::Add => {
                        let left_type = self.infer_type(left);
                        let right_type = self.infer_type(right);
                        if matches!(
                            (left_type.as_deref(), right_type.as_deref()),
                            (Some("string"), _) | (_, Some("string"))
                        ) {
                            return err(
                                "string concatenation is not supported by the native backend yet",
                            );
                        }
                        "+"
                    }
                    BinOp::Sub => "-",
                    BinOp::Mul => "*",
                    BinOp::Div | BinOp::Rem => {
                        if *op == BinOp::Div {
                            "/"
                        } else {
                            "%"
                        }
                    }
                    BinOp::Eq => "==",
                    BinOp::Ne => "!=",
                    BinOp::Lt => "<",
                    BinOp::Le => "<=",
                    BinOp::Gt => ">",
                    BinOp::Ge => ">=",
                    BinOp::And => "&&",
                    BinOp::Or => "||",
                    other => {
                        return err(format!(
                            "operator {other:?} is not supported by the native backend yet"
                        ));
                    }
                };
                let left = self.gen_expr(left)?;
                let right = self.gen_expr(right)?;
                Ok(format!("({left} {op_text} {right})"))
            }
            Expr::Unary(op, operand) => {
                let inner = self.gen_expr(operand)?;
                match op {
                    UnOp::Neg => Ok(format!("(-{inner})")),
                    UnOp::Not => Ok(format!("(!{inner})")),
                    other => err(format!(
                        "operator {other:?} is not supported by the native backend yet"
                    )),
                }
            }
            Expr::Call(callee, args) => {
                let name = match callee.as_ref() {
                    Expr::Var(name) => name.clone(),
                    _ => return err("method calls are not supported by the native backend yet"),
                };
                match name.as_str() {
                    "println" | "print" => self.gen_printf(args, name == "println"),
                    "len" | "append" | "sleep" | "is_ok" | "is_err" | "is_some" | "is_none"
                    | "unwrap" | "unwrap_or" | "unwrap_result_or" => err(format!(
                        "builtin '{name}' is not supported by the native backend yet"
                    )),
                    _ => {
                        if !self.fn_rets.contains_key(&name) {
                            return err(format!(
                                "function '{name}' is not supported by the native backend yet"
                            ));
                        }
                        let mut call_args = Vec::with_capacity(args.len());
                        for arg in args {
                            call_args.push(self.gen_expr(arg)?);
                        }
                        Ok(format!("{}({})", mangle_fn(&name), call_args.join(", ")))
                    }
                }
            }
            other => err(format!(
                "{} is not supported by the native backend yet",
                expr_kind(other)
            )),
        }
    }

    fn gen_printf(&mut self, args: &[Expr], newline: bool) -> Result<String, CodegenError> {
        let mut parts: Vec<String> = Vec::new();
        let mut c_args: Vec<String> = Vec::new();
        for arg in args {
            match arg {
                Expr::Literal(ast::Literal::Str(text)) => {
                    parts.push("%s".to_string());
                    c_args.push(c_string_literal(text));
                }
                Expr::Literal(ast::Literal::Bool(value)) => {
                    parts.push("%s".to_string());
                    c_args.push(if *value { "\"true\"" } else { "\"false\"" }.to_string());
                }
                Expr::Literal(ast::Literal::Int(n)) => {
                    parts.push("%lld".to_string());
                    c_args.push(format!("(long long){n}"));
                }
                Expr::Literal(ast::Literal::Float(f)) => {
                    parts.push("%g".to_string());
                    c_args.push(if f.fract() == 0.0 && f.is_finite() {
                        format!("{f:.1}")
                    } else {
                        f.to_string()
                    });
                }
                other => {
                    let type_name = self.infer_type(other).ok_or_else(|| CodegenError {
                        message: format!(
                            "cannot print {} in the native backend yet",
                            expr_kind(other)
                        ),
                    })?;
                    let value = self.gen_expr(other)?;
                    match type_name.as_str() {
                        "string" => {
                            parts.push("%s".to_string());
                            c_args.push(value);
                        }
                        "float" => {
                            parts.push("%g".to_string());
                            c_args.push(value);
                        }
                        "bool" => {
                            parts.push("%s".to_string());
                            c_args.push(format!("({value} ? \"true\" : \"false\")"));
                        }
                        _ => {
                            parts.push("%lld".to_string());
                            c_args.push(format!("(long long)({value})"));
                        }
                    }
                }
            }
        }
        let mut fmt = parts.join(" ");
        if newline {
            fmt.push_str("\\n");
        }
        if c_args.is_empty() {
            Ok(format!("printf(\"{fmt}\")"))
        } else {
            Ok(format!("printf(\"{fmt}\", {})", c_args.join(", ")))
        }
    }

    fn infer_type(&self, expr: &Expr) -> Option<String> {
        match expr {
            Expr::Literal(literal) => Some(match literal {
                ast::Literal::Int(_) => "int".to_string(),
                ast::Literal::Float(_) => "float".to_string(),
                ast::Literal::Str(_) => "string".to_string(),
                ast::Literal::Bool(_) => "bool".to_string(),
                _ => return None,
            }),
            Expr::Var(name) => self.var_types.get(name).cloned(),
            Expr::Call(callee, _) => match callee.as_ref() {
                Expr::Var(name) => self.fn_rets.get(name).cloned(),
                _ => None,
            },
            Expr::Binary(op, _, _) => match op {
                BinOp::Eq
                | BinOp::Ne
                | BinOp::Lt
                | BinOp::Le
                | BinOp::Gt
                | BinOp::Ge
                | BinOp::And
                | BinOp::Or => Some("bool".to_string()),
                BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => {
                    Some("int".to_string())
                }
                _ => None,
            },
            Expr::Unary(op, operand) => match op {
                UnOp::Not => Some("bool".to_string()),
                UnOp::Neg => self.infer_type(operand),
                _ => None,
            },
            _ => None,
        }
    }
}

fn expr_kind(expr: &Expr) -> &'static str {
    match expr {
        Expr::Call(_, _) => "calls",
        Expr::MethodCall(_, _, _) => "method calls",
        Expr::Field(_, _) => "field access",
        Expr::Index(_, _) => "indexing",
        Expr::If(_, _, _) => "if expressions",
        Expr::Match(_, _) => "match expressions",
        Expr::While(_, _) => "while loops",
        Expr::For(_, _, _) => "for loops",
        Expr::Loop(_) => "loop expressions",
        Expr::Block(_) => "blocks",
        Expr::AsyncBlock(_) => "async blocks",
        Expr::Await(_) => "await",
        Expr::Spawn(_) => "spawn",
        Expr::Try(_) => "the ? operator",
        Expr::Range(_, _) => "ranges",
        Expr::StructLit { .. } => "struct literals",
        Expr::ArrayLit(_) => "list literals",
        Expr::TupleLit(_) => "tuple literals",
        Expr::Closure { .. } => "closures",
        Expr::Assign(_, _) => "compound assignment",
        Expr::Cast(_, _) => "casts",
        _ => "this expression",
    }
}
