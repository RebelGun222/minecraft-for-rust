use crate::{
    auth::Player, chunk, crypto, read_string, read_varint, wire::*, write_string, write_varint,
};
use anyhow::{Context, Result, bail, ensure};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

type Socket = Wire<TcpStream>;

pub fn connect(host: &str, port: u16, player: Player) -> Result<()> {
    let stream = (host, port)
        .to_socket_addrs()?
        .take(8)
        .find_map(|addr| TcpStream::connect_timeout(&addr, Duration::from_secs(5)).ok())
        .context("server unreachable")?;
    stream.set_read_timeout(Some(Duration::from_secs(20)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    stream.set_nodelay(true)?;
    let mut wire = Wire::new(stream);
    let mut hello = vec![];
    write_varint(crate::PROTOCOL_VERSION, &mut hello);
    write_string(host, &mut hello)?;
    hello.extend(port.to_be_bytes());
    hello.push(2);
    wire.send(0, &hello)?;
    let mut start = vec![];
    write_string(&player.name, &mut start)?;
    start.extend(player.id.as_bytes());
    wire.send(0, &start)?;
    let deadline = Instant::now() + Duration::from_secs(120);
    login(&mut wire, &player, deadline).context("Login")?;
    drop(player);
    configure(&mut wire, deadline).context("Configuration")?;
    play(&mut wire, deadline).context("Play")
}

fn next(wire: &mut Socket, limit: Instant) -> Result<Vec<u8>> {
    ensure!(Instant::now() < limit, "first chunk deadline exceeded");
    wire.recv()
}

fn no_cookie(wire: &mut Socket, id: u8, mut data: &[u8]) -> Result<()> {
    let mut response = Vec::new();
    write_string(read_string(&mut data)?, &mut response)?;
    ensure!(data.is_empty(), "bad cookie request");
    response.push(0);
    wire.send(id, &response)
}

fn decline_pack(wire: &mut Socket, id: u8, data: &[u8]) -> Result<()> {
    let mut response = data.get(..16).context("bad resource pack id")?.to_vec();
    response.push(1);
    wire.send(id, &response)
}

fn finished(mut data: &[u8], player: &Player) -> Result<u8> {
    let profile = take(&mut data, 16)?;
    let name = read_string(&mut data)?;
    ensure!(
        name.eq_ignore_ascii_case(&player.name),
        "profile name mismatch"
    );
    if player.online() {
        ensure!(profile == player.id.as_bytes(), "profile UUID mismatch");
    }
    for _ in 0..count(&mut data, 1024)? {
        read_string(&mut data)?;
        read_string(&mut data)?;
        if byte(&mut data)? != 0 {
            read_string(&mut data)?;
        }
    }
    take(&mut data, 16)?; // session UUID
    let flags = byte(&mut data)?;
    ensure!(data.is_empty(), "trailing Login Finished fields");
    Ok(flags)
}

fn login(wire: &mut Socket, player: &Player, limit: Instant) -> Result<()> {
    let mut pending = None;
    let mut compression = None;
    let mut authorized = false;
    for _ in 0..128 {
        let packet = next(wire, limit)?;
        let mut data = packet.as_slice();
        let id = read_varint(&mut data)?;
        let flags = match id {
            0 => bail!(
                "server rejected login: {:?}",
                read_string(&mut data)?
                    .chars()
                    .take(500)
                    .collect::<String>()
            ),
            1 => {
                ensure!(
                    wire.crypto.is_none() && pending.is_none(),
                    "repeated key request"
                );
                let key = crypto::exchange(data, &player.name)?;
                if let Some(hash) = key.join_digest {
                    player.authorize(&hash)?;
                    authorized = true;
                }
                wire.send(1, &key.reply)?;
                pending = Some(key.ciphers);
                continue;
            }
            2 => finished(data, player)?,
            3 => {
                ensure!(
                    compression.is_none() && wire.threshold.is_none(),
                    "repeated compression"
                );
                compression = Some(count(&mut data, i32::MAX as usize)?);
                ensure!(data.is_empty(), "bad compression threshold");
                continue;
            }
            4 => {
                let mut reply = Vec::new();
                write_varint(read_varint(&mut data)?, &mut reply);
                reply.push(0);
                wire.send(2, &reply)?;
                continue;
            }
            5 => {
                no_cookie(wire, 4, data)?;
                continue;
            }
            6 if data.len() == 1 => data[0],
            _ => bail!("unknown login packet {id}"),
        };
        ensure!(flags & !3 == 0, "unknown connection flags");
        if flags & 1 != 0 {
            ensure!(pending.is_some(), "missing session keys");
        }
        if flags & 2 != 0 {
            ensure!(compression.is_some(), "missing compression threshold");
        }
        if id == 2 {
            ensure!(
                !player.online() || authorized,
                "server did not verify online profile"
            );
            ensure!(
                pending.is_none() || flags & 1 != 0,
                "encryption not activated"
            );
            ensure!(
                compression.is_none() || flags & 2 != 0,
                "compression not activated"
            );
        }
        // Both acknowledgements are sent with the OLD stream options.
        wire.send(if id == 2 { 3 } else { 5 }, &[])?;
        if flags & 1 != 0 {
            wire.crypto = pending.take();
        }
        if flags & 2 != 0 {
            wire.threshold = compression.take();
        }
        if id == 2 {
            println!(
                "Login OK / encrypted={} / compression={:?}",
                wire.crypto.is_some(),
                wire.threshold
            );
            return Ok(());
        }
    }
    bail!("login packet limit")
}

fn configure(wire: &mut Socket, limit: Instant) -> Result<()> {
    let mut brand = vec![];
    write_string("minecraft:brand", &mut brand)?;
    write_string("minecraft-rust", &mut brand)?;
    wire.send(2, &brand)?;
    let mut info = vec![];
    write_string("ru_ru", &mut info)?;
    info.extend([4, 0, 1, 127, 1, 0, 0, 0]);
    wire.send(0, &info)?;
    let mut registries = 0;
    for _ in 0..4096 {
        let packet = next(wire, limit)?;
        let mut data = packet.as_slice();
        match read_varint(&mut data)? {
            0 => no_cookie(wire, 1, data)?,
            2 => bail!("server disconnected during configuration"),
            3 => {
                ensure!(data.is_empty(), "bad finish configuration");
                wire.send(3, &[])?;
                println!("Configuration OK / {registries} registry packets");
                return Ok(());
            }
            4 if data.len() == 8 => wire.send(4, data)?,
            5 if data.len() == 4 => wire.send(5, data)?,
            7 => {
                read_string(&mut data)?;
                count(&mut data, 1_000_000)?;
                registries += 1;
            }
            9 => decline_pack(wire, 6, data)?,
            12 => bail!("server transfer not supported"),
            15 => wire.send(7, &[0])?, // no cached data packs
            20 => bail!("server requires manual acceptance of its code of conduct"),
            1 | 6 | 8 | 10 | 11 | 13 | 14 | 16..=19 | 21 => (),
            id => bail!("invalid configuration packet {id}"),
        }
    }
    bail!("configuration packet limit")
}

#[derive(Default)]
struct Pose {
    xyz: [f64; 3],
    angles: [f32; 2],
}

impl Pose {
    fn teleport(&mut self, wire: &mut Socket, mut data: &[u8]) -> Result<()> {
        let mut ack = vec![];
        write_varint(read_varint(&mut data)?, &mut ack);
        ensure!(data.len() == 60, "bad position length");
        let flags = u32::from_be_bytes(data[56..].try_into()?);
        for (i, v) in self.xyz.iter_mut().enumerate() {
            let previous = if flags & (1 << i) != 0 { *v } else { 0.0 };
            *v = f64::from_be_bytes(array(&mut data)?) + previous;
            ensure!(v.is_finite(), "invalid coordinate");
            ack.extend(v.to_be_bytes());
        }
        take(&mut data, 24)?; // velocity
        for (i, v) in self.angles.iter_mut().enumerate() {
            let previous = if flags & (8 << i) != 0 { *v } else { 0.0 };
            *v = f32::from_be_bytes(array(&mut data)?) + previous;
            ensure!(v.is_finite(), "invalid angle");
            ack.extend(v.to_be_bytes());
        }
        wire.send(0, &ack)
    }
}

fn play(wire: &mut Socket, limit: Instant) -> Result<()> {
    let mut joined = false;
    let mut batch = false;
    let mut first = None;
    let mut pose = Pose::default();
    for _ in 0..32768 {
        let packet = next(wire, limit)?;
        let mut data = packet.as_slice();
        match read_varint(&mut data)? {
            12 => {
                read_varint(&mut data)?;
                wire.send(11, &4f32.to_be_bytes())?;
                batch = false;
            }
            13 => batch = true,
            22 => no_cookie(wire, 21, data)?,
            33 => bail!("disconnected by server before first chunk"),
            46 => {
                ensure!(data.len() == 8, "invalid keepalive");
                wire.send(28, data)?;
            }
            47 => {
                ensure!(joined, "chunk before play login");
                let column = chunk::decode(data)?;
                first.get_or_insert(column);
            }
            51 => {
                let entity = i32::from_be_bytes(array(&mut data)?);
                ensure!(!data.is_empty(), "truncated play login");
                println!("Play / entity {entity}");
                joined = true;
            }
            63 => {
                ensure!(data.len() == 4, "invalid ping");
                wire.send(45, data)?;
            }
            74 => pose.teleport(wire, data)?,
            83 => decline_pack(wire, 50, data)?,
            121 => bail!("reconfiguration requested before first chunk"),
            _ => (),
        }
        if !batch && let Some(column) = first.as_ref() {
            let blocks: usize = column.sections.iter().map(|s| s.blocks.len()).sum();
            let biomes: usize = column.sections.iter().map(|s| s.biomes.len()).sum();
            let filled: usize = column.sections.iter().map(|s| s.non_air as usize).sum();
            let fluids: usize = column.sections.iter().map(|s| s.fluids as usize).sum();
            println!(
                "Chunk ({}, {}) / {} sections / {blocks} blocks / {biomes} biome cells / {filled} non-air / {fluids} fluids",
                column.x,
                column.z,
                column.sections.len()
            );
            return Ok(());
        }
    }
    bail!("play packet limit")
}
