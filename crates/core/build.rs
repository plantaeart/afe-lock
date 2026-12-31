//! The words are built into the program: build again when a table changes.

fn main() {
    println!("cargo:rerun-if-changed=locales");
}
