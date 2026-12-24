const VARIANTS: [&str; 3] = ["utf8", "ansi", "java8"];

fn main() {
    println!("cargo:rerun-if-changed=manifests");
    let root = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    for bin in VARIANTS {
        let arg = |value: &str| println!("cargo:rustc-link-arg-bin={bin}={value}");
        arg("/MANIFEST:EMBED");
        arg(&format!("/MANIFESTINPUT:{root}\\manifests\\{bin}.xml"));
        arg("/EXPORT:NvOptimusEnablement,DATA");
        arg("/EXPORT:AmdPowerXpressRequestHighPerformance,DATA");
        // Reproducible output.
        arg("/Brepro");
    }
}
