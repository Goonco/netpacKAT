#![cfg(feature = "katch")]

use katch2::parser::parse_expressions;
use netpackat::{compare::same_ast, parser::parse, transpiler::transpile};
use std::{fs, path::PathBuf};

#[test]
fn transpile_examples() {
    let mut dirs = vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples")];

    let mut checked = 0;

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

            // Only process accept examples
            let name = path.file_stem().unwrap().to_string_lossy();

            if name.split('_').nth(1) != Some("accept") {
                continue;
            }

            let reference = path.with_extension("k2");
            let file = path.display();

            // Read source and reference
            let source = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{file}: {e}"));

            let target = fs::read_to_string(&reference)
                .unwrap_or_else(|e| panic!("{}: {e}", reference.display()));

            // Parse and transpile NetPacKAT
            let ast = parse(&source).unwrap_or_else(|e| panic!("{file}: {}", e.message));

            let actual = transpile(&ast).unwrap_or_else(|e| panic!("{file}: {e:?}"));

            // Parse reference NetKAT
            let policies = parse_expressions(&target)
                .unwrap_or_else(|e| panic!("{}: {e}", reference.display()));

            let [expected] = policies.as_slice() else {
                panic!("{}: expected one policy", reference.display());
            };

            // Compare desugared ASTs
            let matched = same_ast(&actual, expected).unwrap_or_else(|e| panic!("{file}: {e}"));

            assert!(
                matched,
                "{file}: AST mismatch\nExpected: {expected}\nActual: {actual}"
            );

            checked += 1;
            println!("PASS {file}");
        }
    }

    assert!(checked > 0, "No accept examples found");

    println!("{checked} examples passed");
}
