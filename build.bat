@echo off
echo Building mcp-generator...
cargo build --release
if %errorlevel% equ 0 (
    echo Build successful.
    copy target\release\mcp-generator.exe mcp.exe /Y
) else (
    echo Build failed.
    exit /b %errorlevel%
)
