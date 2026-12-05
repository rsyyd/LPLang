//! Line-based formatter for the Stage 0 subset.
//!
//! The formatter never rewrites code: it normalizes indentation by brace
//! depth, trims trailing whitespace, converts stale `#` comments to `//`,
//! collapses blank-line runs, and keeps every comment attached to the code
//! line that follows it. Braces inside string literals are ignored.

use anyhow::Result;

const INDENT: &str = "    ";

/// Counts `{` minus `}` outside of string literals.
fn brace_delta(code: &str) -> i32 {
    let mut delta = 0;
    let mut in_string = false;
    let mut escaped = false;
    let mut chars = code.chars().peekable();
    while let Some(ch) = chars.next() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '/' if chars.peek() == Some(&'/') => break, // line comment
            '{' => delta += 1,
            '}' => delta -= 1,
            _ => {}
        }
    }
    delta
}

/// Strips string literal contents and line comments so brace counting and
/// indentation checks see only code.
fn code_part(line: &str) -> String {
    let mut out = String::new();
    let mut in_string = false;
    let mut escaped = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => {
                in_string = true;
                out.push(ch);
            }
            '/' if chars.peek() == Some(&'/') => break,
            _ => out.push(ch),
        }
    }
    out
}

pub fn format(source: &str) -> Result<String> {
    let mut out: Vec<String> = Vec::new();
    let mut level: i32 = 0;
    // Comment lines waiting to be indented like the next code line.
    let mut pending_comments: Vec<String> = Vec::new();

    let flush_comments_at = |out: &mut Vec<String>, level: i32, pending: &mut Vec<String>| {
        let indent = INDENT.repeat(level.max(0) as usize);
        for comment in pending.drain(..) {
            out.push(format!("{indent}{comment}"));
        }
    };

    for raw in source.lines() {
        let trimmed_end = raw.trim_end();
        let trimmed = trimmed_end.trim_start();
        if trimmed.is_empty() {
            // A blank line releases buffered comments at the current level.
            flush_comments_at(&mut out, level, &mut pending_comments);
            if !matches!(out.last(), Some(last) if last.is_empty()) {
                out.push(String::new());
            }
            continue;
        }

        if trimmed.starts_with('#') {
            // Stale `#` comments become `//` comments.
            pending_comments.push(format!("//{}", &trimmed[1..]));
            continue;
        }
        if trimmed.starts_with("//") {
            pending_comments.push(trimmed.to_string());
            continue;
        }

        let code = code_part(trimmed_end);
        let delta = brace_delta(&code);
        // A line that opens with `}` belongs one level lower, but comments
        // before it stay at the closing block's indentation.
        let (line_level, comment_level) = if trimmed.starts_with('}') {
            (level - 1, level)
        } else {
            (level, level)
        };
        flush_comments_at(&mut out, comment_level, &mut pending_comments);
        out.push(format!(
            "{}{}",
            INDENT.repeat(line_level.max(0) as usize),
            trimmed
        ));
        level = (level + delta).max(0);
    }
    // Trailing comments at end of file keep the last level.
    flush_comments_at(&mut out, level, &mut pending_comments);

    // Collapse blank-line runs and drop leading/trailing blanks.
    let mut cleaned: Vec<String> = Vec::new();
    for line in out {
        if line.is_empty() && matches!(cleaned.last(), Some(last) if last.is_empty()) {
            continue;
        }
        cleaned.push(line);
    }
    while matches!(cleaned.first(), Some(first) if first.is_empty()) {
        cleaned.remove(0);
    }
    while matches!(cleaned.last(), Some(last) if last.is_empty()) {
        cleaned.pop();
    }

    let mut result = cleaned.join("\n");
    if !result.is_empty() {
        result.push('\n');
    }
    Ok(result)
}
