//! One JSON request and one verdict per line, in input order.
use katch2::{
    aut::Aut,
    desugar::desugar,
    expr::{Exp, Expr},
    netpackat, parser,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{self, BufRead};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Language {
    NetKat,
    NetPacKat,
}

#[derive(Deserialize)]
struct Request {
    id: String,
    language: Language,
    correct: String,
    buggy: String,
    patch: String,
}

type PolicyError = (&'static str, String);

fn compile(source: &str, language: Language) -> Result<Exp, PolicyError> {
    let policy = match language {
        Language::NetKat => {
            let mut policies = parser::parse_expressions(source).map_err(|e| {
                let location = e
                    .span
                    .map(|s| format!("{}:{}: ", s.start_line, s.start_column))
                    .unwrap_or_default();
                ("parse_error", format!("{location}{}", e.message))
            })?;
            if policies.len() != 1 {
                return Err((
                    "parse_error",
                    format!("Expected one policy, found {}", policies.len()),
                ));
            }
            policies.pop().unwrap()
        }
        Language::NetPacKat => {
            let ast = netpackat::parse(source).map_err(|e| {
                let pos = e.span.start;
                (
                    "parse_error",
                    format!("{}:{}: {}", pos.line, pos.column, e.message),
                )
            })?;
            netpackat::typecheck(&ast).map_err(|e| ("type_error", e.message))?;
            netpackat::transpiler::transpile(&ast)
                .map_err(|e| ("transpile_error", format!("{e:?}")))?
        }
    };
    desugar(&policy).map_err(|e| ("desugar_error", e.message))
}

// Emptiness of the symmetric difference checks both inclusions, including
// assignments and packet histories. Size the automaton for both policies.
fn equivalent(left: &Exp, right: &Exp) -> Result<bool, String> {
    let mut aut = Aut::new(left.num_fields().max(right.num_fields()));
    aut.is_empty_expr(&Expr::xor(left.clone(), right.clone()))
        .map_err(|e| e.to_string())
}

fn verify(req: &Request) -> Result<Value, String> {
    // Broken references and engine errors must not count as failed repairs.
    let correct = compile(&req.correct, req.language)
        .map_err(|(stage, msg)| format!("invalid reference ({stage}): {msg}"))?;
    let buggy = compile(&req.buggy, req.language)
        .map_err(|(stage, msg)| format!("invalid mutant ({stage}): {msg}"))?;
    let patch = match compile(&req.patch, req.language) {
        Ok(expr) => expr,
        Err((stage, message)) => {
            return Ok(json!({"status": stage, "message": message}));
        }
    };
    let status = if equivalent(&patch, &correct)? {
        "equivalent"
    } else if equivalent(&patch, &buggy)? {
        "same_as_buggy"
    } else {
        "different"
    };
    Ok(json!({"status": status}))
}

fn main() -> Result<(), String> {
    for line in io::stdin().lock().lines() {
        let input = line.map_err(|e| e.to_string())?;
        let req: Request = serde_json::from_str(&input).map_err(|e| e.to_string())?;
        let result = verify(&req).map_err(|e| format!("{}: {e}", req.id))?;
        println!("{result}");
    }
    Ok(())
}
