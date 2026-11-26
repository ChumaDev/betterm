//! Bind-address policy (ADR 0008).
//!
//! The server refuses to bind a non-loopback address unless TLS is configured
//! or `BETTERM_ALLOW_INSECURE_HTTP=1` is set. TLS support is not implemented
//! yet, so the caller passes `tls_configured = false` until it is.

use core::fmt;
use std::net::SocketAddr;

/// Environment variable that allows plain HTTP on a non-loopback address.
pub const INSECURE_HTTP_ENV: &str = "BETTERM_ALLOW_INSECURE_HTTP";

/// How the server may serve requests on the address it was asked to bind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindMode {
    /// Plain HTTP on a loopback address. Only processes on this machine can connect.
    Loopback,
    /// TLS is configured. This variant is reachable once TLS support lands.
    Tls,
    /// Plain HTTP on a non-loopback address, allowed by `BETTERM_ALLOW_INSECURE_HTTP=1`.
    /// The caller logs a warning.
    InsecureHttp,
}

/// The bind was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindError {
    /// A non-loopback address was requested without TLS and without the insecure-HTTP flag.
    NonLoopbackWithoutTls,
}

impl fmt::Display for BindError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonLoopbackWithoutTls => write!(
                f,
                "refusing to bind a non-loopback address without TLS; set {INSECURE_HTTP_ENV}=1 to allow plain HTTP"
            ),
        }
    }
}

impl std::error::Error for BindError {}

/// Decides whether the server may bind `addr`.
///
/// Rules, in order: TLS configured is always accepted. A loopback address is
/// accepted over plain HTTP. Any other address is accepted only when
/// `insecure_http_allowed` is set, and the caller must warn about it.
///
/// # Errors
///
/// Returns [`BindError::NonLoopbackWithoutTls`] for a non-loopback address
/// without TLS and without the flag. The error message carries no address.
pub fn check_bind_address(
    addr: SocketAddr,
    tls_configured: bool,
    insecure_http_allowed: bool,
) -> Result<BindMode, BindError> {
    if tls_configured {
        return Ok(BindMode::Tls);
    }
    if addr.ip().is_loopback() {
        return Ok(BindMode::Loopback);
    }
    if insecure_http_allowed {
        return Ok(BindMode::InsecureHttp);
    }
    Err(BindError::NonLoopbackWithoutTls)
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

    use super::*;

    const PORT: u16 = 8080;

    fn addr(ip: IpAddr) -> SocketAddr {
        SocketAddr::new(ip, PORT)
    }

    #[test]
    fn ipv4_loopback_is_allowed_over_plain_http() {
        let result = check_bind_address(addr(Ipv4Addr::LOCALHOST.into()), false, false);
        assert_eq!(result, Ok(BindMode::Loopback));
    }

    #[test]
    fn ipv6_loopback_is_allowed_over_plain_http() {
        let result = check_bind_address(addr(Ipv6Addr::LOCALHOST.into()), false, false);
        assert_eq!(result, Ok(BindMode::Loopback));
    }

    #[test]
    fn wildcard_address_is_refused_without_tls_or_flag() {
        let result = check_bind_address(addr(Ipv4Addr::UNSPECIFIED.into()), false, false);
        assert_eq!(result, Err(BindError::NonLoopbackWithoutTls));
    }

    #[test]
    fn lan_address_is_refused_without_tls_or_flag() {
        let lan = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 10));
        assert_eq!(
            check_bind_address(addr(lan), false, false),
            Err(BindError::NonLoopbackWithoutTls)
        );
    }

    #[test]
    fn insecure_flag_allows_a_non_loopback_address_as_insecure_http() {
        let result = check_bind_address(addr(Ipv4Addr::UNSPECIFIED.into()), false, true);
        assert_eq!(result, Ok(BindMode::InsecureHttp));
    }

    #[test]
    fn tls_allows_a_non_loopback_address() {
        let result = check_bind_address(addr(Ipv4Addr::UNSPECIFIED.into()), true, false);
        assert_eq!(result, Ok(BindMode::Tls));
    }

    #[test]
    fn refusal_message_names_the_flag_and_not_the_address() {
        let message = BindError::NonLoopbackWithoutTls.to_string();
        assert!(message.contains(INSECURE_HTTP_ENV));
        assert!(!message.contains("0.0.0.0"));
    }
}
