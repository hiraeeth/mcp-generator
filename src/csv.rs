use std::collections::BTreeMap;
use std::collections::HashMap;
use std::collections::HashSet;

use crate::config::Config;
use crate::util;

fn read_srg_classes(path: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let content = match util::read_file(path) {
        Some(c) => c,
        None => return map,
    };
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("FD: ") {
            let parts: Vec<&str> = rest.split_whitespace().collect();
            if parts.len() >= 2 {
                if let Some(slash) = parts[1].rfind('/') {
                    let class = parts[1][..slash].replace('/', ".");
                    let id = parts[1][slash + 1..].to_string();
                    map.insert(id, class);
                }
            }
        } else if let Some(rest) = line.strip_prefix("MD: ") {
            let parts: Vec<&str> = rest.split_whitespace().collect();
            if parts.len() >= 3 {
                if let Some(slash) = parts[2].rfind('/') {
                    let class = parts[2][..slash].replace('/', ".");
                    let id = parts[2][slash + 1..].to_string();
                    map.insert(id, class);
                }
            }
        }
    }
    map
}

fn parse_and_emit(
    out: &mut String,
    content: &Option<String>,
    ns: &str,
    nl: &str,
    srg_classes: &HashMap<String, String>,
) {
    let text = match content {
        Some(c) => {
            out.push_str(&format!("namespace {} {{{}{}", ns, nl, nl));
            c
        }
        None => return,
    };
    let mut seen = HashSet::new();
    for line in text.lines().skip(1) {
        let parts: Vec<&str> = line.splitn(4, ',').collect();
        if parts.len() < 2 || parts[1].is_empty() {
            continue;
        }
        let ident = util::make_ident(parts[1], parts[0], &mut seen);
        let class_comment = srg_classes
            .get(parts[0])
            .map(|c| format!(" // {}", c))
            .unwrap_or_default();
        out.push_str(&format!(
            "    inline constexpr char {}[] = \"{}\";{}{}",
            ident, parts[0], class_comment, nl
        ));
    }
    out.push_str(&format!("}}{}{}", nl, nl));
}

fn emit_class_hpp(
    fc: &Option<String>,
    mc: &Option<String>,
    srg_classes: &HashMap<String, String>,
    nl: &str,
    config: &Config,
) -> Option<String> {
    if srg_classes.is_empty() {
        return None;
    }

    let mut by_class: BTreeMap<String, (Vec<(String, String)>, Vec<(String, String)>)> =
        BTreeMap::new();
    if let Some(text) = fc {
        for line in text.lines().skip(1) {
            let parts: Vec<&str> = line.splitn(4, ',').collect();
            if parts.len() < 2 || parts[1].is_empty() {
                continue;
            }
            if let Some(class_name) = srg_classes.get(parts[0]) {
                by_class
                    .entry(class_name.clone())
                    .or_default()
                    .0
                    .push((parts[1].to_string(), parts[0].to_string()));
            }
        }
    }
    if let Some(text) = mc {
        for line in text.lines().skip(1) {
            let parts: Vec<&str> = line.splitn(4, ',').collect();
            if parts.len() < 2 || parts[1].is_empty() {
                continue;
            }
            if let Some(class_name) = srg_classes.get(parts[0]) {
                by_class
                    .entry(class_name.clone())
                    .or_default()
                    .1
                    .push((parts[1].to_string(), parts[0].to_string()));
            }
        }
    }

    if by_class.is_empty() {
        return None;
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
            for (name, searge) in class_fields {
                let ident = util::make_ident(name, searge, &mut seen);
                out.push_str(&format!(
                    "    inline constexpr char {}[] = \"{}\";{}",
                    ident, searge, nl
                ));
            }
            out.push_str(&util::close_ns(&ns_fields, nl, config.ns_style));
        }
        if !class_methods.is_empty() {
            let ns_methods = format!("{}::methods", ns);
            out.push_str(&util::open_ns(&ns_methods, nl, config.ns_style));
            let mut seen: HashSet<String> = HashSet::new();
            for (name, searge) in class_methods {
                let ident = util::make_ident(name, searge, &mut seen);
                out.push_str(&format!(
                    "    inline constexpr char {}[] = \"{}\";{}",
                    ident, searge, nl
                ));
            }
            out.push_str(&util::close_ns(&ns_methods, nl, config.ns_style));
        }
    }

    Some(out)
}

pub fn process(nl: &str, config: &Config) -> Option<(String, Option<String>, Vec<&'static str>)> {
    let fc = util::read_file("fields.csv");
    let mc = util::read_file("methods.csv");
    let pc = util::read_file("params.csv");

    if fc.is_none() && mc.is_none() && pc.is_none() {
        return None;
    }

    let mut out = util::hpp_header(nl);
    out.push_str(&format!("namespace mcp {{{}{}", nl, nl));

    let srg_classes = read_srg_classes("joined.srg");
    parse_and_emit(&mut out, &fc, "fields", nl, &srg_classes);
    parse_and_emit(&mut out, &mc, "methods", nl, &srg_classes);
    parse_and_emit(&mut out, &pc, "params", nl, &srg_classes);

    out.push_str(&format!("}}{}", nl));

    let mut parts = vec![];
    if fc.is_some() {
        parts.push("fields");
    }
    if mc.is_some() {
        parts.push("methods");
    }
    if pc.is_some() {
        parts.push("params");
    }

    let class_hpp = if config.generate_class_hpp {
        emit_class_hpp(&fc, &mc, &srg_classes, nl, config)
    } else {
        None
    };
    Some((out, class_hpp, parts))
}
