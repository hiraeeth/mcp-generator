use std::collections::HashSet;
use std::fs::File;
use std::io::Read;

pub fn read_file(path: &str) -> Option<String> {
    let mut f = File::open(path).ok()?;
    let mut s = String::new();
    f.read_to_string(&mut s).ok()?;
    Some(s)
}

pub fn to_snake_case(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let n = chars.len();
    let mut result = String::new();

    for i in 0..n {
        let c = chars[i];
        if c == '$' || c == '-' {
            result.push('_');
        } else if c.is_ascii_uppercase() {
            let prev_lower = i > 0 && chars[i - 1].is_ascii_lowercase();
            let next_lower = i + 1 < n && chars[i + 1].is_ascii_lowercase();
            let prev_upper = i > 0 && chars[i - 1].is_ascii_uppercase();
            if i > 0 && (prev_lower || (next_lower && prev_upper)) {
                result.push('_');
            }
            result.push(c.to_ascii_lowercase());
        } else {
            result.push(c);
        }
    }

    let mut out = String::new();
    let mut prev_us = false;
    for c in result.chars() {
        if c == '_' {
            if !prev_us {
                out.push(c);
            }
            prev_us = true;
        } else {
            out.push(c);
            prev_us = false;
        }
    }

    if out
        .chars()
        .next()
        .map(|c| c.is_ascii_digit())
        .unwrap_or(false)
    {
        out.insert(0, '_');
    }

    out
}

fn srg_num(searge: &str) -> &str {
    searge
        .split('_')
        .find(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
        .unwrap_or(searge)
}

pub fn make_ident(name: &str, searge: &str, seen: &mut HashSet<String>) -> String {
    const RESERVED: &[&str] = &[
        "alignas",
        "alignof",
        "and",
        "and_eq",
        "asm",
        "auto",
        "bitand",
        "bitor",
        "bool",
        "break",
        "case",
        "catch",
        "char",
        "class",
        "compl",
        "const",
        "constexpr",
        "const_cast",
        "continue",
        "decltype",
        "default",
        "delete",
        "do",
        "double",
        "dynamic_cast",
        "else",
        "enum",
        "explicit",
        "export",
        "extern",
        "false",
        "float",
        "for",
        "friend",
        "goto",
        "if",
        "inline",
        "int",
        "long",
        "mutable",
        "namespace",
        "new",
        "noexcept",
        "not",
        "not_eq",
        "nullptr",
        "operator",
        "or",
        "or_eq",
        "private",
        "protected",
        "public",
        "register",
        "reinterpret_cast",
        "return",
        "short",
        "signed",
        "sizeof",
        "static",
        "static_cast",
        "struct",
        "switch",
        "template",
        "this",
        "throw",
        "true",
        "try",
        "typedef",
        "typeid",
        "typename",
        "union",
        "unsigned",
        "using",
        "virtual",
        "void",
        "volatile",
        "wchar_t",
        "while",
        "xor",
        "xor_eq",
    ];

    let num = srg_num(searge);
    let snake = to_snake_case(name);
    let base = if snake.is_empty() {
        format!("unnamed_{}", num)
    } else if RESERVED.contains(&snake.as_str()) {
        format!("{}_{}", snake, num)
    } else {
        snake
    };

    if !seen.contains(&base) {
        seen.insert(base.clone());
        return base;
    }
    let alt = format!("{}_{}", base, num);
    if !seen.contains(&alt) {
        seen.insert(alt.clone());
        return alt;
    }
    let fallback = format!("{}_{}", base, to_snake_case(searge));
    seen.insert(fallback.clone());
    fallback
}

pub fn to_ns_path(class_name: &str) -> String {
    let mut iter = class_name.split('.');
    let first = iter.next().unwrap_or("");
    if matches!(first, "net" | "com" | "org" | "io") {
        iter.collect::<Vec<_>>().join("::")
    } else {
        std::iter::once(first)
            .chain(iter)
            .collect::<Vec<_>>()
            .join("::")
    }
}

#[derive(Clone, Copy)]
pub enum NsStyle {
    Cpp17,
    Traditional,
}

pub fn open_ns(ns_path: &str, nl: &str, style: NsStyle) -> String {
    match style {
        NsStyle::Cpp17 => format!("namespace {} {{{}", ns_path, nl),
        NsStyle::Traditional => {
            let mut out = String::new();
            for part in ns_path.split("::") {
                out.push_str(&format!("namespace {} {{{}", part, nl));
            }
            out
        }
    }
}

pub fn close_ns(ns_path: &str, nl: &str, style: NsStyle) -> String {
    match style {
        NsStyle::Cpp17 => format!("}}{}{}", nl, nl),
        NsStyle::Traditional => {
            let depth = ns_path.split("::").count();
            let mut out = String::new();
            for _ in 0..depth {
                out.push('}');
                out.push_str(nl);
            }
            out.push_str(nl);
            out
        }
    }
}

pub fn hpp_header(nl: &str) -> String {
    format!(
        "// AUTO-GENERATED with hiraeeth/mcp-generator{nl}\
         // Repository: https://github.com/hiraeeth/mcp-generator{nl}\
         {nl}\
         #pragma once{nl}\
         {nl}",
        nl = nl
    )
}
