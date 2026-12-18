mod auth;
mod chunk;
mod crypto;
mod session;
mod wire;

use std::{
    env,
    io::{self, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const PROTOCOL_VERSION: u32 = 779;
const MAX_PACKET_SIZE: usize = 0x1f_ffff;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn write_varint(mut value: u32, output: &mut Vec<u8>) {
    loop {
        let mut byte = (value & 0x7f) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        output.push(byte);
        if value == 0 {
            break;
        }
    }
}

fn read_varint(input: &mut impl Read) -> io::Result<u32> {
    let mut value = 0u32;
    for index in 0..5 {
        let mut byte = [0u8];
        input.read_exact(&mut byte)?;
        if index == 4 && byte[0] & 0xf0 != 0 {
            return Err(invalid("VarInt exceeds 32 bits"));
        }
        value |= ((byte[0] & 0x7f) as u32) << (7 * index);
        if byte[0] & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err(invalid("VarInt exceeds five bytes"))
}

fn read_string<'a>(input: &mut &'a [u8]) -> io::Result<&'a str> {
    let length = read_varint(input)? as usize;
    if length > MAX_PACKET_SIZE || length > input.len() {
        return Err(invalid("invalid string length"));
    }
    let (value, rest) = input.split_at(length);
    *input = rest;
    std::str::from_utf8(value).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

fn write_string(input: &str, output: &mut Vec<u8>) -> io::Result<()> {
    if input.len() > 32767 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "string too large",
        ));
    }
    write_varint(input.len() as u32, output);
    output.extend_from_slice(input.as_bytes());
    Ok(())
}

fn send_packet(writer: &mut impl Write, payload: &[u8]) -> io::Result<()> {
    if payload.len() > MAX_PACKET_SIZE {
        return Err(invalid("outgoing packet too large"));
    }
    let mut header = Vec::new();
    write_varint(payload.len() as u32, &mut header);
    writer.write_all(&header)?;
    writer.write_all(payload)
}

fn receive_packet(reader: &mut impl Read) -> io::Result<Vec<u8>> {
    let length = read_varint(reader)? as usize;
    if length > MAX_PACKET_SIZE {
        return Err(invalid("incoming packet too large"));
    }
    let mut packet = vec![0u8; length];
    reader.read_exact(&mut packet)?;
    Ok(packet)
}

fn handshake(host: &str, port: u16) -> io::Result<Vec<u8>> {
    let mut packet = vec![0];
    write_varint(PROTOCOL_VERSION, &mut packet);
    write_string(host, &mut packet)?;
    packet.extend_from_slice(&port.to_be_bytes());
    write_varint(1, &mut packet);
    Ok(packet)
}

fn status(host: &str, port: u16, ping: bool) -> io::Result<()> {
    let mut stream = None;
    for addr in (host, port).to_socket_addrs()? {
        if let Ok(connected) = TcpStream::connect_timeout(&addr, Duration::from_secs(5)) {
            stream = Some(connected);
            break;
        }
    }
    let mut stream =
        stream.ok_or_else(|| io::Error::new(io::ErrorKind::NotConnected, "server unreachable"))?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    send_packet(&mut stream, &handshake(host, port)?)?;
    send_packet(&mut stream, &[0])?;
    let response = receive_packet(&mut stream)?;
    let mut response = response.as_slice();
    if read_varint(&mut response)? != 0 {
        return Err(invalid("unexpected status packet"));
    }
    let json = read_string(&mut response)?;
    if !response.is_empty() {
        return Err(invalid("trailing bytes in status packet"));
    }
    let parsed: serde_json::Value =
        serde_json::from_str(json).map_err(|_| invalid("invalid status JSON"))?;
    println!("{parsed}");
    if ping {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_millis() as i64;
        let mut payload = vec![1];
        payload.extend_from_slice(&stamp.to_be_bytes());
        let start = Instant::now();
        send_packet(&mut stream, &payload)?;
        let reply = receive_packet(&mut stream)?;
        let mut reply = reply.as_slice();
        if read_varint(&mut reply)? != 1 || reply.len() != 8 {
            return Err(invalid("unexpected pong packet"));
        }
        let echoed = i64::from_be_bytes(
            reply
                .try_into()
                .map_err(|_| invalid("invalid pong bytes"))?,
        );
        if echoed != stamp {
            return Err(invalid("pong mismatch"));
        }
        println!(
            "Status ping RTT: {:.2} ms",
            start.elapsed().as_secs_f64() * 1000.0
        );
    }
    Ok(())
}

fn prompt(label: &str, default: &str) -> anyhow::Result<String> {
    print!("{label} [{default}] > ");
    io::stdout().flush()?;
    let mut line = String::new();
    anyhow::ensure!(io::stdin().read_line(&mut line)? > 0, "input closed");
    let value = line.trim();
    Ok(if value.is_empty() { default } else { value }.to_owned())
}

fn menu() -> anyhow::Result<()> {
    println!("Minecraft for Rust 0.2   /   Java 26.4.1   /   протокол 779");
    println!("Проверка соединения до первого чанка. Без графики.");
    println!(
        "1. Статус и задержка\n2. Вход на тестовый сервер по нику\n3. Вход через Microsoft\n0. Выход"
    );
    let mode = match prompt("Режим", "1")?.as_str() {
        "1" => "ping",
        "2" => "join",
        "3" => "online",
        "0" => return Ok(()),
        _ => anyhow::bail!("Неизвестный режим"),
    };
    let mut args = vec![
        mode.to_owned(),
        prompt("Сервер", "127.0.0.1")?,
        prompt("Порт", "25565")?,
    ];
    if mode == "join" {
        args.push(prompt("Ник", "Steve")?);
    } else if mode == "online" {
        args.push(prompt("Client ID твоего приложения Microsoft", "")?);
    }
    run(&args)
}

fn main() -> anyhow::Result<()> {
    use std::io::IsTerminal;
    let args: Vec<_> = env::args().skip(1).collect();
    if args.is_empty() && io::stdin().is_terminal() {
        let result = menu();
        if let Err(e) = &result {
            eprintln!("Ошибка: {e:#}");
        }
        let _ = prompt("Нажми Enter для выхода", "");
        if result.is_err() {
            std::process::exit(1);
        }
        return Ok(());
    }
    run(&args)
}

fn run(args: &[String]) -> anyhow::Result<()> {
    match args {
        [] => help(),
        [cmd] if cmd == "--help" || cmd == "-h" => help(),
        [cmd, host, rest @ ..] if matches!(cmd.as_str(), "status" | "ping") && rest.len() <= 1 => {
            check_host(host)?;
            let port = rest
                .first()
                .map(|p| p.parse())
                .transpose()?
                .unwrap_or(25565);
            status(host, port, cmd == "ping")?;
        }
        [cmd, host, port, identity] if cmd == "join" || cmd == "online" => {
            check_host(host)?;
            let port: u16 = port.parse()?;
            anyhow::ensure!(port != 0, "invalid port");
            let player = if cmd == "online" {
                auth::Player::microsoft(identity)?
            } else {
                auth::Player::local(identity)?
            };
            session::connect(host, port, player)?;
        }
        _ => anyhow::bail!("Invalid arguments. Run minecraft-rust --help"),
    }
    Ok(())
}

fn check_host(host: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        !host.is_empty()
            && host.encode_utf16().count() <= 255
            && !host.chars().any(char::is_control),
        "invalid hostname"
    );
    Ok(())
}

fn help() {
    println!(
        "Minecraft Rust {} / 26.4.1 (779) - receive first chunk and exit",
        env!("CARGO_PKG_VERSION")
    );
    println!("minecraft-rust status|ping HOST [PORT]");
    println!("minecraft-rust join HOST PORT NAME           (local test account)");
    println!("minecraft-rust online HOST PORT APP_CLIENT_ID (Microsoft device login)");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn varint_roundtrip() {
        for number in [0, 1, 127, 128, 255, 779, 16384, i32::MAX as u32, u32::MAX] {
            let mut out = vec![];
            write_varint(number, &mut out);
            assert_eq!(read_varint(&mut out.as_slice()).unwrap(), number);
        }
    }
    #[test]
    fn rejects_invalid_varint() {
        assert!(read_varint(&mut &[255u8; 5][..]).is_err());
    }
    #[test]
    fn packet_roundtrip() {
        let mut encoded = vec![];
        send_packet(&mut encoded, &[0, 1, 2]).unwrap();
        assert_eq!(
            receive_packet(&mut encoded.as_slice()).unwrap(),
            vec![0, 1, 2]
        );
    }
    #[test]
    fn oversized_packet() {
        let mut encoded = vec![];
        write_varint((MAX_PACKET_SIZE + 1) as u32, &mut encoded);
        assert!(receive_packet(&mut encoded.as_slice()).is_err());
    }
    #[test]
    fn string_roundtrip() {
        let mut out = vec![];
        write_string("Привет", &mut out).unwrap();
        let mut inp = out.as_slice();
        assert_eq!(read_string(&mut inp).unwrap(), "Привет");
        assert!(inp.is_empty());
    }
    #[test]
    fn handshake_fields() {
        let bytes = handshake("localhost", 25565).unwrap();
        let mut inp = bytes.as_slice();
        assert_eq!(read_varint(&mut inp).unwrap(), 0);
        assert_eq!(read_varint(&mut inp).unwrap(), 779);
        assert_eq!(read_string(&mut inp).unwrap(), "localhost");
        assert_eq!(inp[..2], 25565u16.to_be_bytes());
        inp = &inp[2..];
        assert_eq!(read_varint(&mut inp).unwrap(), 1);
    }
}
