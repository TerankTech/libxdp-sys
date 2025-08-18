use std::env;
use std::path;
use std::process;

fn main() {
    // Set position-independent code flags for compatibility
    // This is required for ARM64 and also for modern x86_64 systems with PIE
    let existing_cflags = env::var("CFLAGS").unwrap_or_default();
    let existing_cxxflags = env::var("CXXFLAGS").unwrap_or_default();
    
    // Append -fPIC if not already present
    let cflags = if !existing_cflags.contains("-fPIC") {
        format!("{} -fPIC", existing_cflags).trim().to_string()
    } else {
        existing_cflags
    };
    
    let cxxflags = if !existing_cxxflags.contains("-fPIC") {
        format!("{} -fPIC", existing_cxxflags).trim().to_string()
    } else {
        existing_cxxflags
    };
    
    env::set_var("CFLAGS", &cflags);
    env::set_var("CXXFLAGS", &cxxflags);
    
    let src_dir = path::PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let xdptools_dir = src_dir.join("xdp-tools");
    let libxdp_dir = xdptools_dir.join("lib/libxdp");
    let headers_dir = xdptools_dir.join("headers/xdp");

    let libbpf_dir = xdptools_dir.join("lib/libbpf/src");
    let bpf_headers_dir = libbpf_dir.join("root/usr/include");

    // Patch the Makefile to work around clang 20 issue
    let makefile_path = libxdp_dir.join("Makefile");
    let makefile_content = std::fs::read_to_string(&makefile_path).unwrap();
    if !makefile_content.contains("-Wno-error=unused-command-line-argument") {
        let patched_content = makefile_content.replace(
            "$(QUIET_CLANG)$(CLANG) -S \\",
            "$(QUIET_CLANG)$(CLANG) -S -Wno-error=unused-command-line-argument \\"
        );
        std::fs::write(&makefile_path, patched_content).unwrap();
    }

    let status = process::Command::new("make")
        .arg("libxdp")
        .env("CFLAGS", &cflags)
        .env("CXXFLAGS", &cxxflags)
        .current_dir(&xdptools_dir)
        .status()
        .expect("could not execute make");

    assert!(status.success(), "make libxdp failed");

    let status = process::Command::new("make")
        .env("CFLAGS", &cflags)
        .env("CXXFLAGS", &cxxflags)
        .current_dir(&libbpf_dir)
        .status()
        .expect("could not execute make");

    assert!(status.success(), "make libbpf failed");

    println!("cargo:rustc-link-search={}", libxdp_dir.display());
    println!("cargo:rustc-link-search={}", libbpf_dir.display());
    println!("cargo:rustc-link-lib=static=xdp");
    println!("cargo:rustc-link-lib=static=bpf");
    println!("cargo:rustc-link-lib=elf");
    println!("cargo:rustc-link-lib=z");

    bindgen::Builder::default()
        .header("bindings.h")
        .generate_inline_functions(true)
        .clang_arg(format!("-I{}", bpf_headers_dir.display()))
        .clang_arg(format!("-I{}", headers_dir.display()))
        .allowlist_var("BPF_.*")
        .allowlist_var("LIBBPF.*")
        .allowlist_var("XDP_.*")
        .allowlist_var("MAX_DISPATCHER_ACTIONS")
        .allowlist_var("XSK_.*")
        .allowlist_var("BTF_.*")
        .allowlist_function("xdp_.*")
        .allowlist_function("libxdp_.*")
        .allowlist_function("xsk_.*")
        .allowlist_function("btf_.*")
        .allowlist_function("bpf_.*")
        .allowlist_type("xsk_.*")
        .allowlist_type("xdp_.*")
        .allowlist_type("bpf_.*")
        .allowlist_type("btf_.*")
        .generate()
        .expect("Unable to generate bindings")
        .write_to_file(src_dir.join("src/bindings.rs"))
        .expect("Couldn't write bindings");
}
