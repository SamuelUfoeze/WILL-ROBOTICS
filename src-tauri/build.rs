fn main() {
    println!("cargo:rustc-link-search=/tmp/gtk-dev/usr/lib/x86_64-linux-gnu");
    tauri_build::build();
}
