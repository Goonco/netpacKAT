use std::iter::Peekable;

use crate::error::ParseError;

use std::num::NonZeroU32;

use super::ast::{Expr, Field, FieldLiteral, Id, Packet, Policy, Schema, SimplePacket};
use super::lexer::{Lexer, Token, TokenKind};

pub fn parse(input: &str) -> Result<Expr, ParseError> {
    let mut parser = Parser::new(Lexer::new(input));
    let expr = parser.parse_expr()?;
    parser.skip(TokenKind::Eof)?;
    Ok(expr)
}

pub struct Parser<'a> {
    lexer: Peekable<Lexer<'a>>,
}

impl<'a> Parser<'a> {
    fn new(lexer: Lexer<'a>) -> Self {
        Self {
            lexer: lexer.peekable(),
        }
    }

    fn consume_token(&mut self) -> Result<Token, ParseError> {
        self.lexer.next().expect("parser read past the EOF token")
    }

    fn skip(&mut self, expected: TokenKind) -> Result<(), ParseError> {
        let token = self.consume_token()?;
        if token.kind == expected {
            return Ok(());
        }

        Err(ParseError::new(
            format!("Expected {}", token_description(&expected)),
            token.span,
        ))
    }

    fn peek_kind(&mut self) -> Result<&TokenKind, ParseError> {
        match self.lexer.peek().expect("parser read past the EOF token") {
            Ok(token) => Ok(&token.kind),
            Err(error) => Err(error.clone()),
        }
    }

    fn parse_expr(&mut self) -> Result<Expr, ParseError> {
        match self.peek_kind()? {
            TokenKind::Packet => self.parse_packet(),
            TokenKind::Let => self.parse_let(),
            TokenKind::Id(_) => Ok(Expr::Var(self.parse_id()?)),
            _ => {
                let token = self.consume_token()?;
                Err(ParseError::new(
                    "Expected an expression".to_owned(),
                    token.span,
                ))
            }
        }
    }

    fn parse_id(&mut self) -> Result<Id, ParseError> {
        let token = self.consume_token()?;
        match token.kind {
            TokenKind::Id(name) => Ok(name),
            _ => Err(ParseError::new("Expected a name".to_owned(), token.span)),
        }
    }

    fn parse_let(&mut self) -> Result<Expr, ParseError> {
        self.skip(TokenKind::Let)?;
        let name = self.parse_id()?;
        self.skip(TokenKind::Colon)?;
        let packet_type = self.parse_packet_type()?;
        self.skip(TokenKind::Eq)?;
        let policy = self.parse_policy()?;
        self.skip(TokenKind::In)?;
        let body = Box::new(self.parse_expr()?);

        Ok(Expr::Let {
            name,
            packet_type,
            policy,
            body,
        })
    }

    fn parse_packet_type(&mut self) -> Result<Packet, ParseError> {
        // packet-type ::= simple-packet-type ("&" simple-packet-type)*
        let mut ty = Packet::singleton(self.parse_simple_packet_type()?);

        while self.peek_kind()? == &TokenKind::Inter {
            self.consume_token()?;
            ty.insert(self.parse_simple_packet_type()?);
        }

        Ok(ty)
    }

    fn parse_simple_packet_type(&mut self) -> Result<SimplePacket, ParseError> {
        // simple-packet-type ::= id ("<" simple-packet-type ">")?
        let name = self.parse_id()?;

        if self.peek_kind()? != &TokenKind::Lt {
            return Ok(SimplePacket::Name(name));
        }

        self.skip(TokenKind::Lt)?;
        let inner = self.parse_simple_packet_type()?;
        self.skip(TokenKind::Gt)?;

        Ok(SimplePacket::App(name, Box::new(inner)))
    }

    fn parse_packet(&mut self) -> Result<Expr, ParseError> {
        // packet <id> { <field-decl>+ } in <expr>
        self.skip(TokenKind::Packet)?;
        let name = self.parse_id()?;
        self.skip(TokenKind::LBrace)?;

        // should have at least one field declaration
        let mut fields = vec![self.parse_field_decl()?];
        while matches!(self.peek_kind()?, TokenKind::Id(_)) {
            fields.push(self.parse_field_decl()?);
        }

        self.skip(TokenKind::RBrace)?;
        self.skip(TokenKind::In)?;
        let body = Box::new(self.parse_expr()?);

        Ok(Expr::Packet { name, fields, body })
    }

    fn parse_field_decl(&mut self) -> Result<Schema, ParseError> {
        // <id> : <field-type>
        let name = self.parse_id()?;
        self.skip(TokenKind::Colon)?;
        let ty = self.parse_field_type()?;
        Ok(Schema { name, ty })
    }

    fn parse_field_type(&mut self) -> Result<Field, ParseError> {
        let token = self.consume_token()?;
        match token.kind {
            TokenKind::Ip4Addr => Ok(Field::Ipv4Addr),
            TokenKind::Bits => {
                self.skip(TokenKind::LBracket)?;
                let width = self.parse_bit_width()?;
                self.skip(TokenKind::RBracket)?;
                Ok(Field::Bits(width))
            }
            _ => Err(ParseError::new(
                "Expected 'bits' or 'ip4_addr'".to_owned(),
                token.span,
            )),
        }
    }

    // ############################
    // #       Parse Policy       #
    // ############################

    fn parse_policy(&mut self) -> Result<Policy, ParseError> {
        // policy ::= sequence ("+" sequence)*
        let mut left = self.parse_sequence()?;
        while self.peek_kind()? == &TokenKind::Plus {
            self.consume_token()?;
            let right = self.parse_sequence()?;
            left = Policy::Union(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_sequence(&mut self) -> Result<Policy, ParseError> {
        // sequence ::= prefix (";" prefix)*
        let mut left = self.parse_prefix()?;
        while self.peek_kind()? == &TokenKind::Semicolon {
            self.consume_token()?;
            let right = self.parse_prefix()?;
            left = Policy::Seq(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_prefix(&mut self) -> Result<Policy, ParseError> {
        // prefix ::= "!"* postfix
        if self.peek_kind()? == &TokenKind::Not {
            self.consume_token()?;
            return Ok(Policy::Neg(Box::new(self.parse_prefix()?)));
        }

        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Result<Policy, ParseError> {
        // postifx ::= atom ("*" | "as" packate-type)*
        let mut policy = self.parse_atom()?;
        loop {
            match self.peek_kind()? {
                TokenKind::Star => {
                    self.consume_token()?;
                    policy = Policy::Star(Box::new(policy));
                }
                TokenKind::As => {
                    self.consume_token()?;
                    let packet_type = self.parse_packet_type()?;
                    policy = Policy::As(Box::new(policy), packet_type);
                }
                _ => return Ok(policy),
            }
        }
    }

    fn parse_atom(&mut self) -> Result<Policy, ParseError> {
        let token = self.consume_token()?;
        match token.kind {
            TokenKind::Number(value) if value == "0" => Ok(Policy::Drop),
            TokenKind::Number(value) if value == "1" => Ok(Policy::Id),
            TokenKind::Dup => Ok(Policy::Dup),
            TokenKind::Id(name) => match self.peek_kind()? {
                TokenKind::Tilde => {
                    self.consume_token()?;
                    Ok(Policy::Test(name, self.parse_field_val()?))
                }
                TokenKind::Assign => {
                    self.consume_token()?;
                    Ok(Policy::Assign(name, self.parse_field_val()?))
                }
                _ => Ok(Policy::Var(name)),
            },
            TokenKind::LParen => {
                let policy = self.parse_policy()?;
                self.skip(TokenKind::RParen)?;
                Ok(policy)
            }
            _ => Err(ParseError::new("Expected a policy".to_owned(), token.span)),
        }
    }

    fn parse_field_val(&mut self) -> Result<FieldLiteral, ParseError> {
        let token: Token = self.consume_token()?;
        match token.kind {
            TokenKind::Number(value) => Ok(FieldLiteral::Decimal(value)),
            TokenKind::BinaryLiteral(value) => Ok(FieldLiteral::Binary(value)),
            TokenKind::HexLiteral(value) => Ok(FieldLiteral::Hex(value)),
            TokenKind::IpLiteral(value) => Ok(FieldLiteral::Ipv4(value)),
            _ => Err(ParseError::new(
                "Expected a field literal".to_owned(),
                token.span,
            )),
        }
    }

    fn parse_bit_width(&mut self) -> Result<NonZeroU32, ParseError> {
        let token = self.consume_token()?;
        let TokenKind::Number(digits) = token.kind else {
            return Err(ParseError::new(
                "Expected a decimal bit width".to_owned(),
                token.span,
            ));
        };

        digits.parse::<NonZeroU32>().map_err(|_| {
            ParseError::new(
                format!("Bit width must be between 1 and {}", u32::MAX),
                token.span,
            )
        })
    }
}

fn token_description(kind: &TokenKind) -> &'static str {
    match kind {
        TokenKind::Inter => "'&'",
        TokenKind::Id(_) => "a name",
        TokenKind::Number(_) => "a decimal number",
        TokenKind::BinaryLiteral(_) => "a binary literal",
        TokenKind::HexLiteral(_) => "a hexadecimal literal",
        TokenKind::IpLiteral(_) => "an IPv4 literal",
        TokenKind::Colon => "':'",
        TokenKind::Assign => "':='",
        TokenKind::Eq => "'='",
        TokenKind::Plus => "'+'",
        TokenKind::Not => "'!'",
        TokenKind::Semicolon => "';'",
        TokenKind::Star => "'*'",
        TokenKind::LParen => "'('",
        TokenKind::RParen => "')'",
        TokenKind::LBracket => "'['",
        TokenKind::RBracket => "']'",
        TokenKind::LBrace => "'{'",
        TokenKind::RBrace => "'}'",
        TokenKind::Lt => "'<'",
        TokenKind::Gt => "'>'",
        TokenKind::Packet => "'packet'",
        TokenKind::Let => "'let'",
        TokenKind::In => "'in'",
        TokenKind::Bits => "'bits'",
        TokenKind::Ip4Addr => "'ip4_addr'",
        TokenKind::Dup => "'dup'",
        TokenKind::As => "'as'",
        TokenKind::Eof => "end of input",
        TokenKind::Tilde => "~",
    }
}
