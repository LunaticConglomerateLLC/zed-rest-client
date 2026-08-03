// Main entry point shim for Zed REST Client extension
//
// This file serves as a thin shim for parity with the project structure documented in plan.md.
// The actual extension entry point is defined in src/lib.rs, which Zed loads as a WASM module.
//
// See Cargo.toml [lib] section for the actual extension entry point configuration.

// The extension is built as a cdylib for WASM, so this main() is not used for the Zed extension.
// It's retained for potential standalone testing or CLI usage in future phases.

fn main() {
    println!("Zed REST Client Extension");
    println!("This extension runs as a Zed WASM module, not as a standalone binary.");
    println!("See src/lib.rs for the extension implementation.");
}

#[cfg(test)]
mod tests {
    #[test]
    fn main_shim_prints_extension_banner() {
        super::main();
    }
}
