use netpackat::{ast::Expr, parser::parse, typechecker::typecheck};
use std::{env, fs, path::Path, process::ExitCode};

fn parse_file(path: &Path) -> Result<Expr, String> {
    let file = path.display();

    let source = fs::read_to_string(path).map_err(|e| std::format!("{file}: {e}"))?;

    parse(&source).map_err(|e| {
        let pos = e.span.start;
        std::format!(
            "{file}:{}:{}: parse error: {}",
            pos.line,
            pos.column,
            e.message
        )
    })
}

fn check_file(path: &Path) -> Result<(), String> {
    let ast = parse_file(path)?;

    typecheck(&ast).map_err(|e| format!("{}: type error: {}", path.display(), e.message))?;

    println!("{}: OK", path.display());
    Ok(())
}

#[cfg(feature = "katch")]
fn transpile_file(path: &Path) -> Result<(), String> {
    use netpackat::transpiler::{TranspileError, transpile};

    let ast = parse_file(path)?;

    let output = transpile(&ast).map_err(|e| {
        let message = match e {
            TranspileError::Type(e) => e.message,
            TranspileError::UnboundPolicy(name) => {
                format!("Unbound policy '{name}'")
            }
        };

        format!("{}: transpile error: {message}", path.display())
    })?;

    println!("{output}");
    Ok(())
}

#[cfg(feature = "mutate")]
fn mutate_file(path: &Path, seed: u64) -> Result<(), String> {
    use netpackat::{
        ast::{FieldLiteral, Id, Packet, Policy},
        mutator::mutate,
        printer::pretty_print,
    };
    use std::collections::HashMap;

    type Pool = HashMap<(Packet, Id), Vec<FieldLiteral>>;

    fn collect(policy: &Policy, ty: &Packet, pool: &mut Pool) {
        use Policy::*;

        match policy {
            Test(field, value) | Assign(field, value) => {
                pool.entry((ty.clone(), field.clone()))
                    .or_default()
                    .push(value.clone());
            }
            Seq(a, b) | Union(a, b) => {
                collect(a, ty, pool);
                collect(b, ty, pool);
            }
            Neg(p) | Star(p) => collect(p, ty, pool),
            As(p, target) => collect(p, target, pool),
            Drop | Id | Var(_) | Dup => {}
        }
    }

    let ast = parse_file(path)?;
    let mut pool = Pool::new();
    let mut expr = &ast;

    loop {
        match expr {
            Expr::Var(_) => break,
            Expr::Packet { body, .. } => expr = body,
            Expr::Let {
                packet_type,
                policy,
                body,
                ..
            } => {
                collect(policy, packet_type, &mut pool);
                expr = body;
            }
        }
    }

    let mutant = mutate(&ast, &pool, seed, 1)
        .map_err(|e| format!("{}: type error: {}", path.display(), e.message))?
        .pop()
        .ok_or_else(|| format!("{}: no valid mutation", path.display()))?;

    print!("{}", pretty_print(&mutant.expr));
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();

    let result = match args.as_slice() {
        [cmd, file] if cmd == "typecheck" => check_file(Path::new(file)),

        #[cfg(feature = "katch")]
        [cmd, file] if cmd == "transpile" => transpile_file(Path::new(file)),

        #[cfg(not(feature = "katch"))]
        [cmd, _] if cmd == "transpile" => {
            eprintln!("Run: cargo run --features katch -- transpile <file.nk2>");
            return ExitCode::from(2);
        }

        #[cfg(feature = "mutate")]
        [cmd, file] if cmd == "mutate" => mutate_file(Path::new(file), 0),

        #[cfg(feature = "mutate")]
        [cmd, file, seed] if cmd == "mutate" => {
            let Some(seed) = seed.to_str().and_then(|s| s.parse::<u64>().ok()) else {
                eprintln!("Seed must be an unsigned 64-bit integer");
                return ExitCode::from(2);
            };

            mutate_file(Path::new(file), seed)
        }

        #[cfg(not(feature = "mutate"))]
        [cmd, ..] if cmd == "mutate" => {
            eprintln!("Run: cargo run --features mutate -- mutate <file.nk2> [seed]");
            return ExitCode::from(2);
        }

        _ => {
            eprintln!("Usage: netpackat <typecheck|transpile|mutate> <file.nk2> [seed]");
            return ExitCode::from(2);
        }
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
