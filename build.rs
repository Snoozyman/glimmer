use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=ui/src");
    println!("cargo:rerun-if-changed=ui/index.html");
    println!("cargo:rerun-if-changed=ui/package.json");
    println!("cargo:rerun-if-changed=ui/vite.config.ts");

    let ui_dir = "ui";

    // Check if bun is available
    let bun_available = Command::new("bun")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    if !bun_available {
        println!("cargo:warning=bun not found, skipping frontend build");
        return;
    }

    // Install dependencies if needed
    if !std::path::Path::new(&format!("{ui_dir}/node_modules")).exists() {
        println!("cargo:warning=Installing frontend dependencies...");
        let status = Command::new("bun")
            .arg("install")
            .current_dir(ui_dir)
            .status()
            .expect("Failed to run bun install");
        if !status.success() {
            panic!("bun install failed");
        }
    }

    // Build frontend
    println!("cargo:warning=Building frontend...");
    let status = Command::new("bun")
        .args(["run", "build"])
        .current_dir(ui_dir)
        .status()
        .expect("Failed to run bun build");
    if !status.success() {
        panic!("bun run build failed");
    }
}
