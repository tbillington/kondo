use std::{fs, process::Command};

#[test]
fn nested_python_caches_are_reported_and_cleaned() {
    let root = std::env::temp_dir().join(format!("kondo-python-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    fs::write(root.join("main.py"), "pass").unwrap();
    for dir in ["src/pkg", "ignored", ".venv", "venv/lib", "src/other"] {
        let cache = root.join(dir).join("__pycache__");
        fs::create_dir_all(&cache).unwrap();
        fs::write(cache.join("mod.pyc"), "data").unwrap();
    }
    fs::write(root.join("venv/pyvenv.cfg"), "").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.join("ignored"), root.join("link")).unwrap();

    let run = |mode: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_kondo"))
            .arg(mode)
            .arg("-I")
            .arg(root.join("ignored"))
            .arg(&root)
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap()
    };

    let preview = run("--dry-run");
    assert!(root.join("src/pkg/__pycache__/mod.pyc").exists());
    let output = run("--all");
    let kept = ["ignored", ".venv", "venv/lib"]
        .iter()
        .all(|dir| root.join(dir).join("__pycache__/mod.pyc").exists());
    let cleaned = ["src/pkg", "src/other"]
        .iter()
        .all(|dir| !root.join(dir).join("__pycache__").exists());
    let source = fs::read_to_string(root.join("main.py")).unwrap();
    fs::remove_dir_all(&root).unwrap();

    for report in [preview, output] {
        assert!(report.contains("8.0B"), "{report}");
        assert_eq!(report.matches("__pycache__").count(), 2);
    }
    assert!(kept && cleaned);
    assert_eq!(source, "pass");
}

#[test]
fn nested_caches_are_counted_once_in_project_sizes() {
    let path = std::env::temp_dir().join(format!("kondo-sizes-{}", std::process::id()));
    fs::create_dir(&path).unwrap();
    for dir in [
        "__pycache__",
        "src/__pycache__",
        ".pytest_cache/__pycache__",
    ] {
        fs::create_dir_all(path.join(dir)).unwrap();
        fs::write(path.join(dir).join("mod.pyc"), "data").unwrap();
    }
    fs::write(path.join("src/mod.py"), "pass").unwrap();
    let project = kondo_lib::Project {
        project_type: kondo_lib::ProjectType::Python,
        path,
    };
    let options = kondo_lib::ScanOptions::default();
    let size = project.size(&options);
    let breakdown = project.size_dirs(&options);
    project.clean();
    let remaining = project.size(&options);
    fs::remove_dir_all(&project.path).unwrap();

    assert_eq!(size, 12);
    assert_eq!(breakdown.artifact_size, size);
    assert_eq!(breakdown.non_artifact_size, 4);
    assert_eq!(remaining, 0);
}
