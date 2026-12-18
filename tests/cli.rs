use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    process::{Command, Output},
    time::Duration,
};

fn local(command: &str, peer: impl FnOnce(&mut TcpStream) + Send + 'static) -> Output {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let join = command == "join";
    let server = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(8)))
            .unwrap();
        let mut handshake = [0; 17];
        socket.read_exact(&mut handshake).unwrap();
        assert_eq!(&handshake[0..5], &[16, 0, 0x8b, 6, 9]);
        assert_eq!(&handshake[5..14], b"127.0.0.1");
        assert_eq!(&handshake[14..16], &port.to_be_bytes());
        assert_eq!(handshake[16], if join { 2 } else { 1 });
        peer(&mut socket);
    });
    let mut cli = Command::new(env!("CARGO_BIN_EXE_minecraft-rust"));
    cli.args([command, "127.0.0.1", &port.to_string()]);
    if command == "join" {
        cli.arg("Steve");
    }
    let out = cli.output().unwrap();
    server.join().unwrap();
    out
}

#[test]
fn status_ping_checks_the_echo() {
    let out = local("ping", |socket| {
        let mut req = [0; 2];
        socket.read_exact(&mut req).unwrap();
        assert_eq!(req, [1, 0]);
        socket.write_all(&[4, 0, 2, b'{', b'}']).unwrap();
        let mut ping = [0; 10];
        socket.read_exact(&mut ping).unwrap();
        assert_eq!(&ping[..2], &[9, 1]);
        socket.write_all(&ping).unwrap();
    });
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("Status ping RTT"));
}

fn start(socket: &mut TcpStream) {
    let mut start = [0; 24];
    socket.read_exact(&mut start).unwrap();
    assert_eq!(&start[..8], b"\x17\x00\x05Steve");
}

#[test]
fn login_failure_is_not_reported_as_success() {
    let out = local("join", |s| {
        start(s);
        s.write_all(b"\x06\x00\x04nope").unwrap();
    });
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("nope"));
}

#[test]
fn rejects_encryption_before_key_exchange() {
    let out = local("join", |s| {
        start(s);
        s.write_all(&[2, 6, 1]).unwrap();
    });
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("missing session keys"));
}

#[test]
fn rejects_compression_without_a_threshold() {
    let out = local("join", |s| {
        start(s);
        s.write_all(&[2, 6, 2]).unwrap();
    });
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("missing compression threshold"));
}
