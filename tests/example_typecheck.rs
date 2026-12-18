use netpackat::{parser::parse, typechecker::typecheck};
use std::{fs, path::PathBuf};

#[test]
fn typecheck_examples() {
    let mut dirs = vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples")];

    let mut accepted = 0;
    let mut rejected = 0;

    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let kind = entry.file_type().unwrap();
            let path = entry.path();

            // Recursively visit subdirectories
            if kind.is_dir() {
                dirs.push(path);
                continue;
            }

            // Only process .nk2 files
            if !kind.is_file() || path.extension().and_then(|s| s.to_str()) != Some("nk2") {
                continue;
            }

            let file = path.display();
            let name = path.file_stem().unwrap().to_string_lossy();

            let source = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{file}: {e}"));

            // All examples must parse successfully
            let ast = parse(&source)
                .map_err(|e| {
                    format!(
                        "{file}:{}:{}: parse error: {}",
                        e.span.start.line, e.span.start.column, e.message
                    )
                })
                .unwrap();

            // Check expected typing result
            match name.split('_').nth(1) {
                Some("accept") => {
                    typecheck(&ast).unwrap_or_else(|e| panic!("{file}: {}", e.message));

                    accepted += 1;
                }

                Some("reject") => {
                    assert!(typecheck(&ast).is_err(), "{file}: expected a type error");

                    rejected += 1;
                }

                _ => panic!("{file}: expected NN_accept_* or NN_reject_*"),
            }

            println!("PASS {file}");
        }
    }

    assert!(
        accepted > 0 && rejected > 0,
        "Missing accept or reject examples"
    );

    println!("{accepted} accept, {rejected} reject");
}
