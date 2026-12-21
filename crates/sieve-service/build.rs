use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=../../assets/sieve.ico");
    println!("cargo:rerun-if-changed=../../assets/sieve-service.manifest");
    println!("cargo:rerun-if-changed=../../BUILD_NUMBER");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(windows)]
    {
        let ver = env!("CARGO_PKG_VERSION");
        let mut parts = ver.split('.').map(|s| s.parse::<u16>().unwrap_or(0));
        let major = parts.next().unwrap_or(1);
        let minor = parts.next().unwrap_or(0);
        let patch = parts.next().unwrap_or(0);
        let build: u16 = include_str!("../../BUILD_NUMBER").trim().parse().expect("BUILD_NUMBER");
        let ver4 = format!("{major}.{minor}.{patch}.{build}");
        let prod_ver = format!("{major}.{minor}.{patch}.0");
        let file_ver_u64 = (u64::from(major) << 48)
            | (u64::from(minor) << 32)
            | (u64::from(patch) << 16)
            | u64::from(build);
        let prod_ver_u64 =
            (u64::from(major) << 48) | (u64::from(minor) << 32) | (u64::from(patch) << 16);
        let mut res = winresource::WindowsResource::new();
        let ico = Path::new("../../assets/sieve.ico");
        assert!(ico.exists(), "assets/sieve.ico is missing");
        res.set_icon("../../assets/sieve.ico");
        let manifest = Path::new("../../assets/sieve-service.manifest");
        assert!(manifest.exists(), "assets/sieve-service.manifest is missing");
        res.set_manifest_file("../../assets/sieve-service.manifest");
        res.set_version_info(winresource::VersionInfo::FILEVERSION, file_ver_u64);
        res.set_version_info(winresource::VersionInfo::PRODUCTVERSION, prod_ver_u64);
        res.set("ProductName", "Sieve");
        res.set(
            "FileDescription",
            "Sieve Driverless Local DPI & DNS Service",
        );
        res.set("CompanyName", "Sieve Open Source Project");
        res.set("LegalCopyright", "MIT License");
        res.set("OriginalFilename", "sieve-service.exe");
        res.set("InternalName", "sieve-service");
        res.set("FileVersion", &ver4);
        res.set("ProductVersion", &prod_ver);
        res.compile().expect("winresource compile failed for sieve-service");
    }
}
