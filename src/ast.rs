use std::collections::BTreeSet;
use std::num::NonZeroU32;

pub type Id = String;

use std::convert::Infallible;

#[derive(Debug)]
pub enum Expr<V = Id> {
    Var(Id),
    Packet {
        name: Id,
        fields: Vec<Schema>,
        body: Box<Expr<V>>,
    },
    Let {
        name: Id,
        packet_type: Packet,
        policy: Policy<V>,
        body: Box<Expr<V>>,
    },
}

pub type ResolvedExpr = Expr<Infallible>;

#[derive(Debug, Clone)]
pub struct Schema {
    pub name: Id,
    pub ty: Field,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Field {
    Bits(NonZeroU32),
    Ipv4Addr,
}

impl Field {
    pub fn width(&self) -> u32 {
        match self {
            Self::Bits(bits) => bits.get(),
            Self::Ipv4Addr => 32,
        }
    }
}

/// A named or nested packet type with no intersections.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SimplePacket {
    Name(Id),
    App(Id, Box<SimplePacket>),
}

impl SimplePacket {
    pub fn flatten(&self) -> Vec<&str> {
        let mut names = Vec::new();
        let mut current = self;

        loop {
            match current {
                Self::Name(name) => {
                    names.push(name.as_str());
                    break;
                }
                Self::App(name, inner) => {
                    names.push(name.as_str());
                    current = inner;
                }
            }
        }

        names
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Packet(BTreeSet<SimplePacket>);

impl Packet {
    pub const TOP: Self = Self(BTreeSet::new());

    pub fn is_top(&self) -> bool {
        self.0.is_empty()
    }

    pub fn singleton(simple: SimplePacket) -> Self {
        Self(BTreeSet::from([simple]))
    }

    pub fn insert(&mut self, simple: SimplePacket) {
        self.0.insert(simple);
    }

    pub fn intersect(&mut self, other: Self) {
        self.0.extend(other.0);
    }

    pub fn simple_types(&self) -> impl ExactSizeIterator<Item = &SimplePacket> {
        self.0.iter()
    }
}

#[derive(Debug, Clone)]
pub enum FieldLiteral {
    Decimal(String),
    Binary(String),
    Hex(String),
    Ipv4(String),
}

impl FieldLiteral {
    /// Return LSB-first bits, preserving explicit binary and hexadecimal widths.
    pub fn to_bits(&self) -> Result<Vec<bool>, String> {
        let invalid = || format!("Invalid literal: {self:?}");
        let (value, width) = match self {
            Self::Decimal(s) => {
                let n = s.parse::<u128>().map_err(|_| invalid())?;
                (n, (u128::BITS - n.leading_zeros()).max(1) as usize)
            }
            Self::Binary(s) => {
                let n = u128::from_str_radix(s, 2).map_err(|_| invalid())?;
                (n, s.len())
            }
            Self::Hex(s) => {
                let n = u128::from_str_radix(s, 16).map_err(|_| invalid())?;
                (n, s.len() * 4)
            }
            Self::Ipv4(s) => {
                let ip = s.parse::<std::net::Ipv4Addr>().map_err(|_| invalid())?;
                (u32::from(ip) as u128, 32)
            }
        };

        Ok((0..width)
            .map(|i| i < 128 && (value >> i) & 1 == 1)
            .collect())
    }
}

#[derive(Debug, Clone)]
pub enum Policy<V = Id> {
    Drop,
    Id,
    Var(V),
    Test(Id, FieldLiteral),
    Assign(Id, FieldLiteral),
    Dup,
    Neg(Box<Policy<V>>),
    Seq(Box<Policy<V>>, Box<Policy<V>>),
    Union(Box<Policy<V>>, Box<Policy<V>>),
    Star(Box<Policy<V>>),
    As(Box<Policy<V>>, Packet),
}

pub type ResolvedPolicy = Policy<std::convert::Infallible>;
