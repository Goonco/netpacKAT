use katch2::{
    desugar::{DesugarError, desugar},
    expr::Expr,
};

/// Compare two NetKAT expressions after desugaring.
pub fn same_ast(lhs: &Expr, rhs: &Expr) -> Result<bool, DesugarError> {
    let lhs = desugar(lhs)?;
    let rhs = desugar(rhs)?;

    Ok(lhs == rhs)
}
