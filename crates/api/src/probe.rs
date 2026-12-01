//! A tiny HTTP client for the API's own container: the compose healthcheck and
//! `rauction-api --get <path>` use it, so the runtime image needs no curl or wget.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use thiserror::Error;

const TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Error)]
pub enum ProbeError {
    #[error("`{0}` is not a host:port address")]
    Address(String),
    #[error("could not talk to the API: {0}")]
    Io(#[from] std::io::Error),
    #[error("the answer is not an HTTP response")]
    Malformed,
}

/// What the API answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub body: String,
}

/// The loopback address of a bind address such as `0.0.0.0:8080` or `[::]:8080`.
///
/// # Errors
/// [`ProbeError::Address`] when `bind` has no port.
pub fn loopback(bind: &str) -> Result<String, ProbeError> {
    match bind.rsplit_once(':') {
        Some((_, port)) if port.parse::<u16>().is_ok() => Ok(format!("127.0.0.1:{port}")),
        _ => Err(ProbeError::Address(bind.to_owned())),
    }
}

/// `GET path` from the server at `addr` (`host:port`), over HTTP/1.0 with a 5 second timeout.
///
/// # Errors
/// [`ProbeError`] when the server cannot be reached or does not answer with HTTP.
pub fn get(addr: &str, path: &str) -> Result<Reply, ProbeError> {
    let target =
        addr.to_socket_addrs()?.next().ok_or_else(|| ProbeError::Address(addr.to_owned()))?;
    let mut stream = TcpStream::connect_timeout(&target, TIMEOUT)?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    let request =
        format!("GET {path} HTTP/1.0\r\nHost: localhost\r\nAccept: application/json\r\n\r\n");
    stream.write_all(request.as_bytes())?;
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw)?;
    parse(&String::from_utf8_lossy(&raw))
}

fn parse(raw: &str) -> Result<Reply, ProbeError> {
    let (head, body) = raw.split_once("\r\n\r\n").ok_or(ProbeError::Malformed)?;
    let status = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse().ok())
        .ok_or(ProbeError::Malformed)?;
    Ok(Reply { status, body: body.to_owned() })
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;
    use std::thread;

    use super::*;

    /// A one-shot server that answers the first request with `response`.
    fn serve(response: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0_u8; 512];
            let read = stream.read(&mut request).unwrap();
            assert!(request.get(..read).unwrap().starts_with(b"GET /x HTTP/1.0"), "request line");
            stream.write_all(response.as_bytes()).unwrap();
        });
        addr
    }

    #[test]
    fn a_reply_has_a_status_and_a_body() {
        let addr = serve("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}");
        assert_eq!(get(&addr, "/x").unwrap(), Reply { status: 200, body: "{}".to_owned() });
    }

    #[test]
    fn an_error_status_is_a_reply_not_an_error() {
        let addr = serve("HTTP/1.1 503 Service Unavailable\r\n\r\nno");
        assert_eq!(get(&addr, "/x").unwrap().status, 503);
    }

    #[test]
    fn garbage_is_malformed_and_a_closed_port_is_an_io_error() {
        let addr = serve("not http");
        assert!(matches!(get(&addr, "/x"), Err(ProbeError::Malformed)));
        let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
        assert!(matches!(get(&closed, "/x"), Err(ProbeError::Io(_))));
    }

    #[test]
    fn the_loopback_address_keeps_the_port() {
        assert_eq!(loopback("0.0.0.0:8080").unwrap(), "127.0.0.1:8080");
        assert_eq!(loopback("[::]:9000").unwrap(), "127.0.0.1:9000");
        assert!(loopback("8080").is_err(), "no host:port");
        assert!(loopback("host:http").is_err(), "no numeric port");
    }
}
