#![windows_subsystem = "windows"]

mod config;
mod csv;
mod mojang;
mod util;

use std::fs::File;
use std::io::Write;

use config::Config;
use util::NsStyle;

#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(hwnd: isize, text: *const u16, caption: *const u16, kind: u32) -> i32;
}

const MB_ICONERROR: u32 = 0x10;
const MB_ICONINFORMATION: u32 = 0x40;

fn msgbox(text: &str, caption: &str, icon: u32) {
    let t: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let c: Vec<u16> = caption.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(0, t.as_ptr(), c.as_ptr(), icon);
    }
}

fn write_file(path: &str, content: &str) -> Result<(), String> {
    let mut f = File::create(path).map_err(|e| format!("Could not create {}: {}", path, e))?;
    f.write_all(content.as_bytes())
        .map_err(|e| format!("Could not write {}: {}", path, e))
}

fn style_label(style: NsStyle) -> &'static str {
    match style {
        NsStyle::Cpp17 => "C++17 (namespace a::b::c)",
        NsStyle::Traditional => "C++11 compatible (traditional nested)",
    }
}

enum Format {
    Csv,
    Mojang,
    Unknown,
}

fn detect_format() -> Format {
    let exists = |p| std::path::Path::new(p).exists();

    if exists("client_mappings.txt") && exists("joined.tsrg") {
        return Format::Mojang;
    }
    if exists("fields.csv") || exists("methods.csv") || exists("params.csv") {
        return Format::Csv;
    }
    Format::Unknown
}

fn run(config: &Config) -> Result<String, String> {
    let nl = "\r\n";

    let (mcp_content, class_content, parts, source_desc) = match detect_format() {
        Format::Csv => {
            let (mcp, cls, parts) = csv::process(nl, config).ok_or_else(|| {
                "No CSV sections could be parsed.\n\n\
                 Verify that fields.csv, methods.csv, or params.csv are valid \
                 and contain at least one mapped entry."
                    .to_string()
            })?;
            (
                mcp,
                cls,
                parts,
                "CSV format (fields.csv / methods.csv / params.csv)",
            )
        }
        Format::Mojang => {
            let (mcp, cls, parts) = mojang::process(nl, config).ok_or_else(|| {
                "The Mojang mapping files could not be parsed.\n\n\
                 Verify that client_mappings.txt and joined.tsrg are not \
                 corrupted and belong to the same Minecraft version."
                    .to_string()
            })?;
            (
                mcp,
                cls,
                parts,
                "Mojang mappings (client_mappings.txt + joined.tsrg)",
            )
        }
        Format::Unknown => {
            return Err("No mapping files found in this directory.\n\n\
                 Place the mapping files alongside this executable and run again.\n\n\
                 Mojang format (1.13+)\n\
                 \x20 client_mappings.txt\n\
                 \x20 joined.tsrg\n\n\
                 CSV format (legacy, e.g. 1.8.9)\n\
                 \x20 fields.csv, methods.csv, params.csv (any subset)"
                .to_string());
        }
    };

    write_file("mcp.hpp", &mcp_content)?;
    let mut generated = vec!["mcp.hpp".to_string()];

    if let Some(cls) = class_content {
        write_file("class.hpp", &cls)?;
        generated.push("class.hpp".to_string());
    }

    let class_status = if config.generate_class_hpp {
        "yes"
    } else {
        "no (disabled in config.json)"
    };

    Ok(format!(
        "Generated successfully.\n\n\
         Files:     {files}\n\
         Source:    {source}\n\
         Sections:  {sections}\n\
         Style:     {style}\n\
         class.hpp: {class}",
        files = generated.join(", "),
        source = source_desc,
        sections = parts.join(", "),
        style = style_label(config.ns_style),
        class = class_status,
    ))
}

fn main() {
    let config = config::load();

    match run(&config) {
        Ok(msg) => msgbox(&msg, "mcp", MB_ICONINFORMATION),
        Err(e) => msgbox(&e, "error", MB_ICONERROR),
    }
}
