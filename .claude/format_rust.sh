#!/bin/bash
# Format Rust files after Write/Edit operations

file_path="$1"

if [[ ! "$file_path" =~ \.rs$ ]]; then
    exit 0
fi

project_root="$(cd "$(dirname "$0")/.." && pwd)"
rust_dir="${project_root}/src-tauri"

if [ ! -d "$rust_dir" ]; then
    exit 0
fi

# Resolve absolute path to the file
if [[ "$file_path" == /* ]]; then
    abs_path="$file_path"
else
    abs_path="${project_root}/${file_path}"
fi

if [ ! -f "$abs_path" ]; then
    exit 0
fi

rustfmt "$abs_path"
