use std::collections::BTreeMap;
use std::collections::HashMap;
use std::collections::HashSet;

use crate::config::Config;
use crate::util;

fn to_jvm_type(t: &str) -> String {
    let t = t.trim();
    if t.ends_with("...") {
        return format!("[{}", to_jvm_type(&t[..t.len() - 3]));
    }
    if t.ends_with("[]") {
        return format!("[{}", to_jvm_type(&t[..t.len() - 2]));
    }
    match t {
        "void" => "V".to_string(),
        "boolean" => "Z".to_string(),
        "byte" => "B".to_string(),
        "char" => "C".to_string(),
        "short" => "S".to_string(),
        "int" => "I".to_string(),
        "long" => "J".to_string(),
        "float" => "F".to_string(),
        "double" => "D".to_string(),
        _ => format!("L{};", t.replace('.', "/")),
    }
}

fn expand_desc(desc: &str, class_map: &HashMap<String, String>) -> String {
    let mut result = String::new();
    let bytes = desc.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'L' {
            i += 1;
            let start = i;
            while i < bytes.len() && bytes[i] != b';' {
                i += 1;
            }
            let class_name = &desc[start..i];
            if i < bytes.len() {
                i += 1;
            }
            if let Some(mojang) = class_map.get(class_name) {
                result.push('L');
                result.push_str(mojang);
                result.push(';');
            } else {
                result.push('L');
                result.push_str(class_name);
                result.push(';');
            }
        } else {
            result.push(bytes[i] as char);
            i += 1;
        }
    }

    result
}

fn strip_line_nums(s: &str) -> &str {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i > 0 && i < b.len() && b[i] == b':' {
        let rest = &s[i + 1..];
        let rb = rest.as_bytes();
        let mut j = 0;
        while j < rb.len() && rb[j].is_ascii_digit() {
            j += 1;
        }
        if j > 0 && j < rb.len() && rb[j] == b':' {
            return &rest[j + 1..];
        }
    }
    s
}

fn parse_method_sig(raw: &str) -> Option<(String, String)> {
    let sig = strip_line_nums(raw.trim());
    let paren = sig.find('(')?;
    let before = sig[..paren].trim();
    let after = &sig[paren + 1..];
    let close = after.rfind(')')?;
    let params_str = &after[..close];

    let tokens: Vec<&str> = before.split_whitespace().collect();
    if tokens.len() < 2 {
        return None;
    }
    let method_name = tokens.last()?.to_string();
    if method_name == "<init>" || method_name == "<clinit>" {
        return None;
    }
    let ret_type = tokens[..tokens.len() - 1].join(" ");

    let params_jvm: String = if params_str.trim().is_empty() {
        String::new()
    } else {
        params_str.split(',').map(|p| to_jvm_type(p)).collect()
    };

    Some((
        method_name,
        format!("({}){}", params_jvm, to_jvm_type(&ret_type)),
    ))
}

#[derive(Clone)]
struct FieldMapping {
    obf: String,
    srg: String,
    mojang: String,
    class_name: String,
}

#[derive(Clone)]
struct MethodMapping {
    obf: String,
    srg: String,
    mojang: String,
    desc: String,
    class_name: String,
}

fn flush_method(cur_method: &mut Option<MethodMapping>, cur_methods: &mut Vec<MethodMapping>) {
    if let Some(m) = cur_method.take() {
        cur_methods.push(m);
    }
}

fn flush_class(
    cur_class: &mut Option<String>,
    cur_fields: &mut Vec<FieldMapping>,
    cur_methods: &mut Vec<MethodMapping>,
    cur_method: &mut Option<MethodMapping>,
    class_fields: &mut HashMap<String, Vec<FieldMapping>>,
    class_methods: &mut HashMap<String, Vec<MethodMapping>>,
) {
    flush_method(cur_method, cur_methods);
    if let Some(cls) = cur_class.take() {
        if !cur_fields.is_empty() {
            class_fields.insert(cls.clone(), std::mem::take(cur_fields));
        }
        if !cur_methods.is_empty() {
            class_methods.insert(cls, std::mem::take(cur_methods));
        }
    }
}

fn parse_tsrg(
    content: &str,
) -> (
    HashMap<String, Vec<FieldMapping>>,
    HashMap<String, Vec<MethodMapping>>,
) {
    let mut class_fields: HashMap<String, Vec<FieldMapping>> = HashMap::new();
    let mut class_methods: HashMap<String, Vec<MethodMapping>> = HashMap::new();
    let mut cur_class: Option<String> = None;
    let mut cur_fields: Vec<FieldMapping> = Vec::new();
    let mut cur_methods: Vec<MethodMapping> = Vec::new();
    let mut cur_method: Option<MethodMapping> = None;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed == "tsrg2 obf srg id" {
            continue;
        }

        let is_class = !line.starts_with(' ') && !line.starts_with('\t');
        let is_param = line.starts_with("\t\t") || line.starts_with("        ");

        if is_class {
            flush_class(
                &mut cur_class,
                &mut cur_fields,
                &mut cur_methods,
                &mut cur_method,
                &mut class_fields,
                &mut class_methods,
            );
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            if parts.len() >= 2 {
                cur_class = Some(parts[0].to_string());
            }
        } else if !is_param && trimmed != "static" {
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            if parts.len() >= 3 && parts[1].starts_with('(') && parts[2].starts_with("m_") {
                flush_method(&mut cur_method, &mut cur_methods);
                cur_method = Some(MethodMapping {
                    obf: parts[0].to_string(),
                    srg: parts[2].to_string(),
                    mojang: String::new(),
                    desc: parts[1].to_string(),
                    class_name: String::new(),
                });
            } else if parts.len() >= 2 && parts[1].starts_with("f_") {
                flush_method(&mut cur_method, &mut cur_methods);
                cur_fields.push(FieldMapping {
                    obf: parts[0].to_string(),
                    srg: parts[1].to_string(),
                    mojang: String::new(),
                    class_name: String::new(),
                });
            }
        }
    }

    flush_class(
        &mut cur_class,
        &mut cur_fields,
        &mut cur_methods,
        &mut cur_method,
        &mut class_fields,
        &mut class_methods,
    );
    (class_fields, class_methods)
}

fn parse_client_mappings(
    content: &str,
) -> (
    HashMap<String, String>,
    HashMap<String, HashMap<String, String>>,
    HashMap<String, HashMap<(String, String), String>>,
) {
    let mut class_map: HashMap<String, String> = HashMap::new();
    let mut field_names: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut method_names: HashMap<String, HashMap<(String, String), String>> = HashMap::new();
    let mut cur_obf: Option<String> = None;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        if !line.starts_with(' ') && line.contains(" -> ") {
            let parts: Vec<&str> = trimmed.splitn(2, " -> ").collect();
            if parts.len() == 2 {
                let mojang = parts[0].replace('.', "/");
                let obf = parts[1].trim_end_matches(':').replace('.', "/");
                class_map.insert(obf.clone(), mojang);
                cur_obf = Some(obf.clone());
                field_names.entry(obf.clone()).or_default();
                method_names.entry(obf).or_default();
            }
        } else if line.starts_with("    ") {
            if let Some(ref obf_class) = cur_obf {
                let inner = line[4..].trim();
                if let Some(sep) = inner.find(" -> ") {
                    let left = &inner[..sep];
                    let right = inner[sep + 4..].trim();
                    if left.contains('(') {
                        if let Some((mname, desc)) = parse_method_sig(left) {
                            method_names
                                .entry(obf_class.clone())
                                .or_default()
                                .entry((right.to_string(), desc))
                                .or_insert(mname);
                        }
                    } else {
                        let fname = left.split_whitespace().last().unwrap_or("");
                        if !fname.is_empty() && !fname.starts_with('$') {
                            field_names
                                .entry(obf_class.clone())
                                .or_default()
                                .entry(right.to_string())
                                .or_insert_with(|| fname.to_string());
                        }
                    }
                }
            }
        }
    }

    (class_map, field_names, method_names)
}

fn merge(
    tsrg_fields: HashMap<String, Vec<FieldMapping>>,
    tsrg_methods: HashMap<String, Vec<MethodMapping>>,
    class_map: &HashMap<String, String>,
    client_fields: HashMap<String, HashMap<String, String>>,
    client_methods: HashMap<String, HashMap<(String, String), String>>,
) -> (Vec<FieldMapping>, Vec<MethodMapping>) {
    let mut fields: Vec<FieldMapping> = Vec::new();
    let mut methods: Vec<MethodMapping> = Vec::new();

    for (cls_obf, field_list) in tsrg_fields {
        let class_name = class_map
            .get(&cls_obf)
            .map(|s| s.replace('/', "."))
            .unwrap_or_else(|| cls_obf.replace('/', "."));
        for mut field in field_list {
            if let Some(cls_map) = client_fields.get(&cls_obf) {
                if let Some(mname) = cls_map.get(&field.obf) {
                    field.mojang = mname.clone();
                }
            }
            if field.mojang.is_empty() {
                field.mojang = field.srg.clone();
            }
            field.class_name = class_name.clone();
            fields.push(field);
        }
    }

    for (cls_obf, method_list) in tsrg_methods {
        let class_name = class_map
            .get(&cls_obf)
            .map(|s| s.replace('/', "."))
            .unwrap_or_else(|| cls_obf.replace('/', "."));
        for mut method in method_list {
            if let Some(cls_map) = client_methods.get(&cls_obf) {
                let expanded = expand_desc(&method.desc, class_map);
                if let Some(mname) = cls_map.get(&(method.obf.clone(), expanded)) {
                    method.mojang = mname.clone();
                }
            }
            if method.mojang.is_empty() {
                method.mojang = method.srg.clone();
            }
            method.class_name = class_name.clone();
            methods.push(method);
        }
    }

    (fields, methods)
}

fn emit_fields(out: &mut String, fields: &[FieldMapping], nl: &str) {
    if fields.is_empty() {
        return;
    }
    out.push_str(&format!("namespace fields {{{}{}", nl, nl));
    let mut seen_srg: HashSet<String> = HashSet::new();
    let mut seen_ident: HashSet<String> = HashSet::new();
    for field in fields {
        if !seen_srg.insert(field.srg.clone()) {
            continue;
        }
        let ident = util::make_ident(&field.mojang, &field.srg, &mut seen_ident);
        out.push_str(&format!(
            "    inline constexpr char {}[] = \"{}\"; // {}{}",
            ident, field.srg, field.class_name, nl
        ));
    }
    out.push_str(&format!("}}{}{}", nl, nl));
}

fn emit_methods(out: &mut String, methods: &[MethodMapping], nl: &str) {
    if methods.is_empty() {
        return;
    }
    out.push_str(&format!("namespace methods {{{}{}", nl, nl));
    let mut seen_srg: HashSet<String> = HashSet::new();
    let mut seen_ident: HashSet<String> = HashSet::new();
    for method in methods {
        if !seen_srg.insert(method.srg.clone()) {
            continue;
        }
        let ident = util::make_ident(&method.mojang, &method.srg, &mut seen_ident);
        out.push_str(&format!(
            "    inline constexpr char {}[] = \"{}\"; // {}{}",
            ident, method.srg, method.class_name, nl
        ));
    }
    out.push_str(&format!("}}{}{}", nl, nl));
}

fn emit_class_hpp(
    fields: &[FieldMapping],
    methods: &[MethodMapping],
    nl: &str,
    config: &Config,
) -> String {
    let mut by_class: BTreeMap<&str, (Vec<&FieldMapping>, Vec<&MethodMapping>)> = BTreeMap::new();
    for f in fields {
        if !f.class_name.is_empty() {
            by_class.entry(&f.class_name).or_default().0.push(f);
        }
    }
    for m in methods {
        if !m.class_name.is_empty() {
            by_class.entry(&m.class_name).or_default().1.push(m);
        }
    }

    let mut out = util::hpp_header(nl);

    for (class_name, (class_fields, class_methods)) in &by_class {
        let ns = util::to_ns_path(class_name);
        if ns.is_empty() {
            continue;
        }
        if !class_fields.is_empty() {
            let ns_fields = format!("{}::fields", ns);
            out.push_str(&util::open_ns(&ns_fields, nl, config.ns_style));
            let mut seen: HashSet<String> = HashSet::new();
            for f in class_fields {
                let ident = util::make_ident(&f.mojang, &f.srg, &mut seen);
                out.push_str(&format!(
                    "    inline constexpr char {}[] = \"{}\";{}",
                    ident, f.srg, nl
                ));
            }
            out.push_str(&util::close_ns(&ns_fields, nl, config.ns_style));
        }
        if !class_methods.is_empty() {
            let ns_methods = format!("{}::methods", ns);
            out.push_str(&util::open_ns(&ns_methods, nl, config.ns_style));
            let mut seen: HashSet<String> = HashSet::new();
            for m in class_methods {
                let ident = util::make_ident(&m.mojang, &m.srg, &mut seen);
                out.push_str(&format!(
                    "    inline constexpr char {}[] = \"{}\";{}",
                    ident, m.srg, nl
                ));
            }
            out.push_str(&util::close_ns(&ns_methods, nl, config.ns_style));
        }
    }

    out
}

pub fn process(nl: &str, config: &Config) -> Option<(String, Option<String>, Vec<&'static str>)> {
    let tsrg_content = util::read_file("joined.tsrg")?;
    let client_content = util::read_file("client_mappings.txt")?;

    let (tsrg_fields, tsrg_methods) = parse_tsrg(&tsrg_content);
    let (class_map, client_fields, client_methods) = parse_client_mappings(&client_content);
    let (fields, methods) = merge(
        tsrg_fields,
        tsrg_methods,
        &class_map,
        client_fields,
        client_methods,
    );

    let mut out = util::hpp_header(nl);
    out.push_str(&format!("namespace mcp {{{}{}", nl, nl));

    let mut parts = vec![];
    if !fields.is_empty() {
        emit_fields(&mut out, &fields, nl);
        parts.push("fields");
    }
    if !methods.is_empty() {
        emit_methods(&mut out, &methods, nl);
        parts.push("methods");
    }

    out.push_str(&format!("}}{}", nl));

    if parts.is_empty() {
        None
    } else {
        let class_hpp = if config.generate_class_hpp {
            Some(emit_class_hpp(&fields, &methods, nl, config))
        } else {
            None
        };
        Some((out, class_hpp, parts))
    }
}
