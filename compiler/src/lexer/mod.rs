use logos::{Logos, Span};
use std::fmt;

#[derive(Logos, Debug, Clone, PartialEq)]
#[logos(skip r"[ \t\r\n\f]+")]
#[logos(skip(r"//[^\n]*", allow_greedy = true))]
pub enum Token {
    #[token("fn")]
    Fn,
    #[token("let")]
    Let,
    #[token("var")]
    Var,
    #[token("mut")]
    Mut,
    #[token("const")]
    Const,
    #[token("struct")]
    Struct,
    #[token("enum")]
    Enum,
    #[token("trait")]
    Trait,
    #[token("impl")]
    Impl,
    #[token("use")]
    Use,
    #[token("import")]
    Import,
    #[token("mod")]
    Mod,
    #[token("pub")]
    Pub,
    #[token("async")]
    Async,
    #[token("await")]
    Await,
    #[token("return")]
    Return,
    #[token("if")]
    If,
    #[token("else")]
    Else,
    #[token("match")]
    Match,
    #[token("for")]
    For,
    #[token("while")]
    While,
    #[token("loop")]
    Loop,
    #[token("break")]
    Break,
    #[token("continue")]
    Continue,
    #[token("nursery")]
    Nursery,
    #[token("spawn")]
    Spawn,
    #[token("unsafe")]
    Unsafe,
    #[token("extern")]
    Extern,
    #[token("static")]
    Static,
    #[token("comptime")]
    Comptime,
    #[token("type")]
    Type,
    #[token("as")]
    As,
    #[token("is")]
    Is,
    #[token("in")]
    In,

    #[token("+")]
    Plus,
    #[token("-")]
    Minus,
    #[token("*")]
    Star,
    #[token("/")]
    Slash,
    #[token("%")]
    Percent,
    #[token("==")]
    EqEq,
    #[token("!=")]
    NotEq,
    #[token("<")]
    Lt,
    #[token("<=")]
    LtEq,
    #[token(">")]
    Gt,
    #[token(">=")]
    GtEq,
    #[token("&&")]
    AndAnd,
    #[token("&")]
    And,
    #[token("||")]
    OrOr,
    #[token("!")]
    Not,
    #[token("=")]
    Assign,
    #[token("+=")]
    PlusEq,
    #[token("-=")]
    MinusEq,
    #[token("*=")]
    StarEq,
    #[token("/=")]
    SlashEq,
    #[token(".")]
    Dot,
    #[token("..")]
    DotDot,
    #[token("...")]
    DotDotDot,
    #[token(",")]
    Comma,
    #[token(":")]
    Colon,
    #[token("::")]
    ColonColon,
    #[token(";")]
    Semi,
    #[token("->")]
    Arrow,
    #[token("=>")]
    FatArrow,
    #[token("|")]
    Pipe,
    #[token("?")]
    Question,
    #[token("@")]
    At,

    #[token("(")]
    LParen,
    #[token(")")]
    RParen,
    #[token("{")]
    LBrace,
    #[token("}")]
    RBrace,
    #[token("[")]
    LBracket,
    #[token("]")]
    RBracket,

    #[token("_", priority = 3)]
    Underscore,

    #[regex(r"[a-zA-Z_][a-zA-Z0-9_]*", |lex| lex.slice().to_string(), priority = 2)]
    Ident(String),

    #[regex(r"[0-9]+(_[0-9]+)*", |lex| lex.slice().replace('_', "").parse().ok())]
    Integer(u64),

    #[regex(r#""([^"\\]|\\.)*""#, |lex| {
        let s = lex.slice();
        let inner = &s[1..s.len() - 1];
        let mut out = String::new();
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some('r') => out.push('\r'),
                    Some('0') => out.push('\0'),
                    Some('\\') => out.push('\\'),
                    Some('"') => out.push('"'),
                    Some('\'') => out.push('\''),
                    // Unknown escapes keep the character, like the Python lexer.
                    Some(other) => out.push(other),
                    None => {}
                }
            } else {
                out.push(c);
            }
        }
        Some(out)
    })]
    String(String),

    #[regex(r"'([^'\\]|\\.)*'", |lex| {
        let s = lex.slice();
        let c = &s[1..s.len()-1];
        Some(c.chars().next().unwrap())
    })]
    Char(char),

    #[regex(r"[0-9]+(_[0-9]+)*\.[0-9]+(_[0-9]+)*", |lex| lex.slice().replace('_', "").parse().ok())]
    Float(f64),

    #[token("true")]
    True,
    #[token("false")]
    False,

    Error,
}

impl Token {
    pub fn span(&self, span: Span) -> SpannedToken {
        SpannedToken {
            token: self.clone(),
            span,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SpannedToken {
    pub token: Token,
    pub span: Span,
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Token::Ident(s) => write!(f, "{}", s),
            Token::Integer(n) => write!(f, "{}", n),
            Token::Float(n) => write!(f, "{}", n),
            Token::String(s) => write!(f, "\"{}\"", s),
            Token::Char(c) => write!(f, "'{}'", c),
            Token::True => write!(f, "true"),
            Token::False => write!(f, "false"),
            _ => write!(f, "{:?}", self),
        }
    }
}

pub struct Lexer {
    source: String,
    filename: String,
}

impl Lexer {
    pub fn new(source: &str, filename: &str) -> Self {
        Self {
            source: source.to_string(),
            filename: filename.to_string(),
        }
    }

    pub fn tokenize(&mut self) -> Vec<SpannedToken> {
        let mut lexer = Token::lexer(&self.source);
        let mut tokens = Vec::new();
        while let Some(token) = lexer.next() {
            let span = lexer.span();
            match token {
                Ok(tok) => tokens.push(tok.span(span)),
                Err(_) => {
                    tokens.push(SpannedToken {
                        token: Token::Error,
                        span,
                    });
                }
            }
        }
        tokens.push(SpannedToken {
            token: Token::Error,
            span: self.source.len()..self.source.len(),
        });
        tokens
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_tokens() {
        let mut lexer = Lexer::new("fn main() { let x = 42; }", "test.lp");
        let tokens = lexer.tokenize();
        assert!(tokens.iter().any(|t| matches!(t.token, Token::Fn)));
        assert!(tokens.iter().any(|t| matches!(t.token, Token::Let)));
        assert!(tokens.iter().any(|t| matches!(t.token, Token::Integer(42))));
    }
}
