fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winres::WindowsResource::new();
        res.set_manifest_file("nami.exe.manifest");
        res.compile().expect("Failed to compile Windows resources");
    }
}
