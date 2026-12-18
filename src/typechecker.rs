use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;

use super::ast::{Expr, Field, Packet, Policy, Schema, SimplePacket};

pub(super) type Layout<'ast> = BTreeMap<&'ast str, (&'ast Field, Range<u32>)>;

#[derive(Debug, Default)]
struct PolicyRequirements<'ast> {
    nominal: Packet,
    fields: HashSet<&'ast str>,
}

pub fn typecheck(expr: &Expr) -> Result<Packet, TypeError> {
    TypeChecker::default().run(expr)
}

#[derive(Debug)]
pub struct TypeError {
    pub message: String,
}

#[derive(Default)]
struct Env<'ast> {
    sigma: HashMap<&'ast str, &'ast [Schema]>,
    pi: HashMap<&'ast str, &'ast Packet>,
    theta: HashSet<&'ast str>,
}

impl<'ast> Env<'ast> {
    fn lookup_sigma(&self, name: &str) -> Result<&'ast [Schema], TypeError> {
        self.sigma.get(name).copied().ok_or_else(|| TypeError {
            message: format!("Unknown packet '{name}'"),
        })
    }

    fn update_sigma(&mut self, name: &'ast str, fields: &'ast [Schema]) -> Result<(), TypeError> {
        if self.sigma.contains_key(name) {
            return Err(TypeError {
                message: format!("Packet '{name}' is already declared"),
            });
        }

        wf_schema(fields)?;
        self.sigma.insert(name, fields);
        Ok(())
    }

    fn lookup_pi(&self, name: &str) -> Result<&'ast Packet, TypeError> {
        self.pi.get(name).copied().ok_or_else(|| TypeError {
            message: format!("Unbound policy '{name}'"),
        })
    }

    fn update_pi(&mut self, name: &'ast str, ty: &'ast Packet) {
        self.pi.insert(name, ty);
    }

    fn lookup_theta(&self, name: &str) -> bool {
        self.theta.contains(name)
    }

    fn update_theta(&mut self, name: &'ast str, is_predicate: bool) {
        if is_predicate {
            self.theta.insert(name);
        } else {
            self.theta.remove(name);
        }
    }

    fn bind_policy(&mut self, name: &'ast str, ty: &'ast Packet, policy: &Policy) {
        let is_predicate = self.is_predicate(policy);

        self.update_pi(name, ty);
        self.update_theta(name, is_predicate);
    }

    fn is_predicate(&self, policy: &Policy) -> bool {
        use Policy::*;

        match policy {
            Drop | Id | Test(..) => true,
            Var(name) => self.lookup_theta(name),
            Neg(inner) | As(inner, _) => self.is_predicate(inner),
            Seq(left, right) | Union(left, right) => {
                self.is_predicate(left) && self.is_predicate(right)
            }
            Assign(..) | Dup | Star(_) => false,
        }
    }

    fn wf_simple(&self, ty: &SimplePacket) -> Result<(), TypeError> {
        match ty {
            SimplePacket::Name(name) => wf_schema(self.lookup_sigma(name)?),
            SimplePacket::App(name, inner) => {
                let outer = SimplePacket::Name(name.clone());

                self.wf_simple(&outer)?;
                self.wf_simple(inner)?;

                let outer_fields = self.fields(&outer)?;
                let inner_fields = self.fields(inner)?;

                if let Some(field) = outer_fields.intersection(&inner_fields).min() {
                    return Err(TypeError {
                        message: format!(
                            "Field '{field}' appears in both '{name}' and its inner packet type"
                        ),
                    });
                }

                Ok(())
            }
        }
    }

    fn wf_packet(&self, ty: &Packet) -> Result<(), TypeError> {
        let mut layouts = Vec::new();

        for simple in ty.simple_types() {
            self.wf_simple(simple)?;
            layouts.push(simple_layout(&self.sigma, simple)?);
        }

        for (i, left) in layouts.iter().enumerate() {
            for right in &layouts[i + 1..] {
                compat(left, right)?;
            }
        }

        Ok(())
    }

    // Top is valid in synthesized requirements, but never in a let or as annotation.
    fn wf_annotation(&self, ty: &Packet) -> Result<(), TypeError> {
        if ty.is_top() {
            return Err(TypeError {
                message: "A packet annotation must contain at least one simple packet".to_owned(),
            });
        }
        self.wf_packet(ty)
    }

    fn fields(&self, simple_packet_type: &SimplePacket) -> Result<HashSet<&'ast str>, TypeError> {
        match simple_packet_type {
            SimplePacket::Name(name) => Ok(self
                .lookup_sigma(name)?
                .iter()
                .map(|field| field.name.as_str())
                .collect()),
            SimplePacket::App(name, inner) => {
                let mut names = self.fields(inner)?;
                names.extend(
                    self.lookup_sigma(name)?
                        .iter()
                        .map(|field| field.name.as_str()),
                );
                Ok(names)
            }
        }
    }

    fn packet_fields(&self, ty: &Packet) -> Result<HashSet<&'ast str>, TypeError> {
        let mut fields = HashSet::new();
        for simple in ty.simple_types() {
            fields.extend(self.fields(simple)?);
        }
        Ok(fields)
    }

    fn check_fields(&self, required: &HashSet<&str>, ty: &Packet) -> Result<(), TypeError> {
        if required.is_empty() {
            return Ok(());
        }
        let available = self.packet_fields(ty)?;
        if let Some(field) = required.difference(&available).min() {
            return Err(TypeError {
                message: format!("Unknown field '{field}' in {ty:?}"),
            });
        }
        Ok(())
    }
}

pub(super) fn simple_layout<'ast>(
    sigma: &HashMap<&'ast str, &'ast [Schema]>,
    ty: &SimplePacket,
) -> Result<Layout<'ast>, TypeError> {
    let mut layout = Layout::new();
    let mut start = 0u32;

    for name in ty.flatten() {
        let fields = sigma.get(name).copied().ok_or_else(|| TypeError {
            message: format!("Unknown packet '{name}'"),
        })?;
        for field in fields {
            let end = start
                .checked_add(field.ty.width())
                .ok_or_else(|| TypeError {
                    message: "Packet width overflow".to_owned(),
                })?;

            layout.insert(field.name.as_str(), (&field.ty, start..end));
            start = end;
        }
    }

    Ok(layout)
}

#[derive(Default)]
struct TypeChecker<'ast> {
    env: Env<'ast>,
}

impl<'ast> TypeChecker<'ast> {
    fn run(&mut self, expr: &'ast Expr) -> Result<Packet, TypeError> {
        self.eval_expr(expr)
    }

    fn eval_expr(&mut self, expr: &'ast Expr) -> Result<Packet, TypeError> {
        match expr {
            Expr::Var(name) => self.env.lookup_pi(name).cloned(),

            Expr::Packet { name, fields, body } => {
                self.env.update_sigma(name, fields)?;
                self.eval_expr(body)
            }

            Expr::Let {
                name,
                packet_type,
                policy,
                body,
            } => {
                self.env.wf_annotation(packet_type)?;
                let req = self.eval_policy(policy)?;
                if !subtype(packet_type, &req.nominal) {
                    return Err(TypeError {
                        message: format!(
                            "Policy '{name}' declares {packet_type:?} but requires {:?}",
                            req.nominal
                        ),
                    });
                }
                self.env.check_fields(&req.fields, packet_type)?;

                self.env.bind_policy(name, packet_type, policy);
                self.eval_expr(body)
            }
        }
    }

    fn eval_policy(&self, policy: &'ast Policy) -> Result<PolicyRequirements<'ast>, TypeError> {
        match policy {
            Policy::Drop | Policy::Id | Policy::Dup => Ok(PolicyRequirements {
                nominal: Packet::TOP,
                fields: HashSet::new(),
            }),

            Policy::Var(name) => Ok(PolicyRequirements {
                nominal: self.env.lookup_pi(name)?.clone(),
                fields: HashSet::new(),
            }),
            Policy::Test(field, _) | Policy::Assign(field, _) => Ok(PolicyRequirements {
                nominal: Packet::TOP,
                fields: HashSet::from([field.as_str()]),
            }),

            Policy::Neg(inner) => {
                let req = self.eval_policy(inner)?;
                if !self.env.is_predicate(inner) {
                    return Err(TypeError {
                        message: "Negation requires a predicate".to_owned(),
                    });
                }
                Ok(req)
            }

            Policy::Star(inner) => self.eval_policy(inner),

            Policy::Seq(left, right) | Policy::Union(left, right) => {
                let mut req = self.eval_policy(left)?;
                let rhs = self.eval_policy(right)?;

                req.nominal.intersect(rhs.nominal);
                req.fields.extend(rhs.fields);

                self.env.wf_packet(&req.nominal)?;

                Ok(req)
            }
            Policy::As(inner, as_type) => {
                let req = self.eval_policy(inner)?;
                self.env.wf_annotation(as_type)?;
                if !reinterpret(&req.nominal, as_type) {
                    return Err(TypeError {
                        message: format!("Cannot reinterpret {:?} as {as_type:?}", req.nominal),
                    });
                }
                self.env.check_fields(&req.fields, as_type)?;

                Ok(PolicyRequirements {
                    nominal: as_type.clone(),
                    fields: HashSet::new(),
                })
            }
        }
    }
}

// #########################################
// #                Helpers                #
// #########################################

fn wf_schema(fields: &[Schema]) -> Result<(), TypeError> {
    if fields.is_empty() {
        return Err(TypeError {
            message: "Packet must declare at least one field".to_owned(),
        });
    }

    let names: HashSet<_> = fields.iter().map(|field| field.name.as_str()).collect();

    if names.len() != fields.len() {
        return Err(TypeError {
            message: "Duplicate field name in packet declaration".to_owned(),
        });
    }

    Ok(())
}

fn compat(left: &Layout, right: &Layout) -> Result<(), TypeError> {
    for (&field, a) in left {
        let Some(b) = right.get(field) else {
            continue;
        };

        if a != b {
            return Err(TypeError {
                message: format!("Conflicting layouts for '{field}': {a:?} vs {b:?}"),
            });
        }
    }

    Ok(())
}

fn subtype_simple(sub: &SimplePacket, sup: &SimplePacket) -> bool {
    use SimplePacket::{App, Name};

    match (sub, sup) {
        (Name(x), Name(y)) => x == y,
        (App(x, _), Name(y)) => x == y,
        (App(x, a), App(y, b)) => x == y && subtype_simple(a, b),
        (Name(_), App(..)) => false,
    }
}

fn subtype(sub: &Packet, sup: &Packet) -> bool {
    sup.simple_types().all(|required| {
        sub.simple_types()
            .any(|provided| subtype_simple(provided, required))
    })
}

fn occurs(required: &SimplePacket, target: &SimplePacket) -> bool {
    subtype_simple(target, required)
        || matches!(target, SimplePacket::App(_, inner) if occurs(required, inner))
}

fn reinterpret(required: &Packet, target: &Packet) -> bool {
    required
        .simple_types()
        .all(|component| target.simple_types().any(|ty| occurs(component, ty)))
}
