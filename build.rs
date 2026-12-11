fn main() {
    println!("cargo::rustc-check-cfg=cfg(specscan_embedded_helper)");

    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        if std::path::Path::new("assets/icons/icon.ico").exists() {
            res.set_icon("assets/icons/icon.ico");
        }

        if std::env::var("PROFILE").as_deref() == Ok("release") {
            res.set_manifest(
                r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="requireAdministrator" uiAccess="false" />
      </requestedPrivileges>
    </security>
  </trustInfo>
</assembly>"#,
            );
        }

        if let Err(e) = res.compile() {
            println!("cargo:warning=Failed to compile Windows resources: {e}");
        }

        let published_helper =
            std::path::Path::new("helper/specscan-sensors/publish/specscan-sensors.exe");
        println!("cargo:rerun-if-changed={}", published_helper.display());
        if published_helper.exists() {
            use flate2::write::GzEncoder;
            use flate2::Compression;
            use std::hash::Hasher;
            use std::io::Write;

            let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR not set");
            let gz_path = std::path::Path::new(&out_dir).join("specscan-sensors.exe.gz");
            let raw = std::fs::read(published_helper).expect("Failed to read published helper");
            let mut fingerprint = std::hash::DefaultHasher::new();
            fingerprint.write(&raw);
            println!(
                "cargo:rustc-env=SPECSCAN_HELPER_HASH={:016x}",
                fingerprint.finish()
            );
            let out_file = std::fs::File::create(&gz_path).expect("Failed to create helper .gz");
            let mut encoder = GzEncoder::new(out_file, Compression::best());
            encoder
                .write_all(&raw)
                .expect("Failed to compress helper exe");
            encoder.finish().expect("Failed to finalize helper .gz");
            println!("cargo:rustc-cfg=specscan_embedded_helper");
        }
    }
}
