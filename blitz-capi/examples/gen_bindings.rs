//! Regenerate the C header, TypeScript declarations and scriptc ffi.json.
//!
//! Run with `cargo run -p blitz-capi --example gen_bindings`.

use std::path::Path;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let app = root.join("examples/scriptc-app");

    std::fs::write(root.join("include/blitz.h"), blitz_capi::c_header())
        .expect("write include/blitz.h");
    std::fs::write(
        app.join("blitz.d.ts"),
        blitz_capi::typescript_declarations(),
    )
    .expect("write blitz.d.ts");
    std::fs::write(
        app.join("ffi.json"),
        blitz_capi::ffi_manifest(
            &[blitz_capi::STATIC_LIB_RELATIVE.into()],
            &[
                "pthread".into(),
                "dl".into(),
                "m".into(),
                "fontconfig".into(),
            ],
        ),
    )
    .expect("write ffi.json");

    println!("generated include/blitz.h, blitz.d.ts and ffi.json");
}
