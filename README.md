# mcp-generator

Generates `mcp.hpp` and `class.hpp` C++ headers from Minecraft mapping files. Each entry maps a human-readable identifier to its SRG string, which can be passed directly to JNI lookup functions at runtime.

## Output

### mcp.hpp

Flat namespace organized by section. Every entry across all classes is deduplicated by SRG.

```cpp
// AUTO-GENERATED with hiraeeth/mcp-generator
// Repository: https://github.com/hiraeeth/mcp-generator

#pragma once

namespace mcp {

namespace fields {
    inline constexpr char level[] = "f_153514_"; // net.minecraft.world.level.Level
    inline constexpr char position[] = "f_337296_"; // net.minecraft.world.entity.Entity
}

namespace methods {
    inline constexpr char get_name[] = "m_7626_"; // net.minecraft.world.entity.Entity
    inline constexpr char use_on[] = "m_6225_"; // net.minecraft.world.item.Item
}

} // namespace mcp
```

### class.hpp

Class-scoped view. Fields and methods are grouped under their owning class, making it self-documenting for JNI work.

```cpp
namespace minecraft::world::entity::Entity::fields {
    inline constexpr char level[] = "f_153514_";
}

namespace minecraft::world::entity::Entity::methods {
    inline constexpr char get_name[] = "m_7626_";
}
```

Identifiers are `snake_case`. C++ reserved words are suffixed with their numeric id. Duplicates that share the same SRG across multiple classes are deduplicated in `mcp.hpp`; `class.hpp` lists each class independently.

## Supported formats

| Format | Required files | Source |
|--------|---------------|--------|
| Mojang | `client_mappings.txt` + `joined.tsrg` | [MCP-Reborn](https://github.com/Hexeption/MCP-Reborn) |
| CSV (MCP) | `fields.csv`, `methods.csv`, `params.csv` | [MCPMappingViewer](https://github.com/bspkrs/MCPMappingViewer) |

Mojang format takes priority if both are present. For CSV, any subset of the three files is accepted. Class comments in `mcp.hpp` and the `class.hpp` file require a `joined.srg` alongside the CSV files.

## Usage

Place the mapping files and `config.json` in the same directory as the executable and run it. `mcp.hpp` and `class.hpp` are written to that directory. A dialog reports the result.

## Configuration

Create a `config.json` in the same directory as the executable to override defaults:

```json
{
    "namespace_style": "c++17",
    "generate_class_hpp": true
}
```

| Option | Values | Default | Description |
|--------|--------|---------|-------------|
| `namespace_style` | `"c++17"`, `"c++11"` | `"c++17"` | `c++17` emits `namespace a::b::c {}`. `c++11` emits traditional nested blocks compatible with C++11 and later. |
| `generate_class_hpp` | `true`, `false` | `true` | Set to `false` to skip generating `class.hpp`. |

If `config.json` is missing or a field is absent, the default is used silently.

## Obtaining mapping files

**MCP Reborn format (up to 1.21+)**

Run MCP-Reborn and copy the build artifacts:

```
projects/mcp/build/mcp/mergeMappings/config/joined.tsrg
```

`client_mappings.txt` is downloaded automatically by MCP-Reborn during its build. Both files must be present together.

**MCP Mapping Viewer format (up to 1.15)**

Open MCPMappingViewer, select the target version and channel, and export the CSV files. Place `joined.srg` alongside them to enable class comments and `class.hpp` generation.

## Build

Requires Rust 1.70 or later. Windows only (uses `user32` for dialogs).

```
cargo build --release
```

The binary is written to `target/release/mcp-generator.exe`.

## How it works

**MCP Reborn format**

The TSRG2 file maps obfuscated names to SRG identifiers (`obf → srg`). The client mappings file maps Mojang source names to obfuscated names (`mojang → obf`). The tool joins these by resolving obfuscated class names in TSRG descriptors against the class map built from client mappings, then matches methods by `(obf_name, jvm_descriptor)` to correctly handle overloaded methods. The result is a complete `mojang → srg` mapping with no reliance on intermediate name formats.

**MCP Mapping Viewer format**

Each CSV row is a direct `searge → name` mapping. The tool reads all three files independently and emits whichever are present. If `joined.srg` is present, each entry in `mcp.hpp` is annotated with its owning class and `class.hpp` is generated.
