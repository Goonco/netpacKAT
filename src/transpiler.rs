use std::collections::HashMap;
use std::ops::Range;

use katch2::expr::{Exp as NetKATExp, Expr as NetKATExpr, Pattern};

use super::ast::{self, Packet, ResolvedExpr as Expr, ResolvedPolicy as Policy, Schema};
use super::typechecker::{Layout, TypeError, simple_layout};

#[derive(Debug)]
pub enum TranspileError {
    Type(TypeError),
    UnboundPolicy(String),
}

pub fn transpile(ast: &ast::Expr) -> Result<NetKATExp, TranspileError> {
    let resolved = resolve(ast, &mut HashMap::new())?;
    Transpiler::default().run(&resolved)
}

#[derive(Default)]
struct Env<'ast> {
    sigma: HashMap<&'ast str, &'ast [Schema]>,

    declared_aliases: HashMap<String, Range<u32>>,
    needed_aliases: HashMap<String, Range<u32>>,
}

impl<'ast> Env<'ast> {
    fn packet_layout(&self, ty: &Packet) -> Result<Layout<'ast>, TranspileError> {
        let mut layout = Layout::new();
        for simple in ty.simple_types() {
            // Type checking already verified that shared fields agree.
            layout.extend(simple_layout(&self.sigma, simple).map_err(TranspileError::Type)?);
        }
        Ok(layout)
    }
}

#[derive(Default)]
struct Transpiler<'ast> {
    env: Env<'ast>,
}

impl<'ast> Transpiler<'ast> {
    fn run(&mut self, ast: &'ast Expr) -> Result<NetKATExp, TranspileError> {
        self.lower_expr(ast)
    }

    fn lower_expr(&mut self, expr: &'ast Expr) -> Result<NetKATExp, TranspileError> {
        match expr {
            Expr::Var(name) => Ok(NetKATExpr::var(name.clone())),
            Expr::Packet { name, fields, body } => {
                self.env.sigma.insert(name.as_str(), fields.as_slice());
                self.lower_expr(body)
            }
            Expr::Let {
                name,
                packet_type,
                policy,
                body,
            } => {
                let layout = self.env.packet_layout(packet_type)?;
                let definition = self.lower_policy(policy, &layout)?;

                let mut aliases: Vec<_> = std::mem::take(&mut self.env.needed_aliases)
                    .into_iter()
                    .filter(|(alias, range)| self.env.declared_aliases.get(alias) != Some(range))
                    .collect();
                aliases.sort_unstable_by(|(left_name, left_range), (right_name, right_range)| {
                    left_range
                        .start
                        .cmp(&right_range.start)
                        .then_with(|| left_name.cmp(right_name))
                });

                self.env.declared_aliases.extend(aliases.iter().cloned());

                let body = self.lower_expr(body)?;
                let mut binding = NetKATExpr::let_in(name.clone(), definition, body);

                for (alias, range) in aliases.into_iter().rev() {
                    binding = NetKATExpr::let_bit_range(alias, range.start, range.end, binding);
                }

                Ok(binding)
            }
        }
    }

    fn lower_policy(
        &mut self,
        policy: &Policy,
        layout: &Layout<'ast>,
    ) -> Result<NetKATExp, TranspileError> {
        Ok(match policy {
            Policy::Drop => NetKATExpr::zero(),
            Policy::Id => NetKATExpr::one(),
            Policy::Dup => NetKATExpr::dup(),
            Policy::Var(never) => match *never {},

            Policy::Neg(p) => NetKATExpr::test_negation(self.lower_policy(p, layout)?),
            Policy::Star(p) => NetKATExpr::star(self.lower_policy(p, layout)?),
            Policy::Seq(p, q) => {
                NetKATExpr::sequence(self.lower_policy(p, layout)?, self.lower_policy(q, layout)?)
            }
            Policy::Union(p, q) => {
                NetKATExpr::union(self.lower_policy(p, layout)?, self.lower_policy(q, layout)?)
            }

            Policy::Test(field, literal) | Policy::Assign(field, literal) => {
                let (_, range) = layout.get(field.as_str()).ok_or_else(|| {
                    TranspileError::Type(TypeError {
                        message: format!("Unknown field '{field}'"),
                    })
                })?;
                let bits = literal.to_bits().map_err(|err| {
                    TranspileError::Type(TypeError {
                        message: format!("Field '{field}': {err}"),
                    })
                })?;
                if bits.len() > range.len() {
                    return Err(TranspileError::Type(TypeError {
                        message: format!(
                            "Literal {literal:?} exceeds {} bits for '{field}'",
                            range.len()
                        ),
                    }));
                }

                let alias = format!("{field}_{}_{}", range.start, range.end);
                self.env.needed_aliases.insert(alias.clone(), range.clone());

                if matches!(policy, Policy::Test(..)) {
                    NetKATExpr::var_match(alias, Pattern::Exact(bits))
                } else {
                    NetKATExpr::var_assign(alias, bits)
                }
            }

            // The enclosing let already places every field at its absolute offset.
            Policy::As(inner, _) => self.lower_policy(inner, layout)?,
        })
    }
}

type Delta<'a> = HashMap<&'a str, Policy>;

fn resolve<'a>(expr: &'a ast::Expr, delta: &mut Delta<'a>) -> Result<Expr, TranspileError> {
    Ok(match expr {
        ast::Expr::Var(name) => Expr::Var(name.clone()),

        ast::Expr::Packet { name, fields, body } => Expr::Packet {
            name: name.clone(),
            fields: fields.clone(),
            body: Box::new(resolve(body, delta)?),
        },

        ast::Expr::Let {
            name,
            packet_type,
            policy,
            body,
        } => {
            let policy = subst(policy, delta)?;
            delta.insert(name.as_str(), policy.clone());

            Expr::Let {
                name: name.clone(),
                packet_type: packet_type.clone(),
                policy,
                body: Box::new(resolve(body, delta)?),
            }
        }
    })
}

fn subst(policy: &ast::Policy, delta: &Delta<'_>) -> Result<Policy, TranspileError> {
    use ast::Policy as P;

    Ok(match policy {
        P::Drop => Policy::Drop,
        P::Id => Policy::Id,
        P::Dup => Policy::Dup,

        P::Var(name) => delta
            .get(name.as_str())
            .cloned()
            .ok_or_else(|| TranspileError::UnboundPolicy(name.clone()))?,

        P::Test(f, v) => Policy::Test(f.clone(), v.clone()),
        P::Assign(f, v) => Policy::Assign(f.clone(), v.clone()),

        P::Neg(p) => Policy::Neg(Box::new(subst(p, delta)?)),

        P::Star(p) => Policy::Star(Box::new(subst(p, delta)?)),

        P::As(p, ty) => Policy::As(Box::new(subst(p, delta)?), ty.clone()),

        P::Seq(p, q) => Policy::Seq(Box::new(subst(p, delta)?), Box::new(subst(q, delta)?)),

        P::Union(p, q) => Policy::Union(Box::new(subst(p, delta)?), Box::new(subst(q, delta)?)),
    })
}
