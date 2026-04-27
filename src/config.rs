use crate::util::{self, NsStyle};

pub struct Config {
    pub ns_style: NsStyle,
    pub generate_class_hpp: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            ns_style: NsStyle::Cpp17,
            generate_class_hpp: true,
        }
    }
}

fn get_str_field<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{}\"", key);
    let pos = json.find(&needle)?;
    let rest = json[pos + needle.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(&rest[..end])
}

fn get_bool_field(json: &str, key: &str) -> Option<bool> {
    let needle = format!("\"{}\"", key);
    let pos = json.find(&needle)?;
    let rest = json[pos + needle.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    if rest.starts_with("true") {
        Some(true)
    } else if rest.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

pub fn load() -> Config {
    let content = match util::read_file("config.json") {
        Some(c) => c,
        None => return Config::default(),
    };

    let ns_style = match get_str_field(&content, "namespace_style") {
        Some("c++17") | Some("cpp17") => NsStyle::Cpp17,
        Some("c++11") | Some("cpp11") | Some("traditional") => NsStyle::Traditional,
        _ => NsStyle::Cpp17,
    };

    let generate_class_hpp = get_bool_field(&content, "generate_class_hpp").unwrap_or(true);

    Config {
        ns_style,
        generate_class_hpp,
    }
}
