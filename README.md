# Minecraft for Rust

Experimental Minecraft **Java Edition 26.4.1** network tooling in **Rust Edition 2024** (protocol **779**).

**Current scope: server-list status + ping only. This is not a playable Minecraft client.** No world loading, rendering, authentication, multiplayer login, or TLauncher integration has been implemented yet.

## Build and test

Install Rust using [rustup](https://rustup.rs/). Then run:

```sh
cargo test
cargo build --release
```

GitHub Actions runs tests on Linux and Windows, then uploads `minecraft-rust.exe` as an artifact when the Windows job succeeds.

## Usage

```sh
cargo run -- status localhost 25565
cargo run -- ping localhost 25565
```

`status` prints the Java server status JSON. `ping` additionally measures the Minecraft status ping/pong round trip. SRV discovery is not supported; use the actual host and port. The client uses connection/read/write timeouts and rejects oversized packets.

## TLauncher

TLauncher starts a Java entry point and **cannot directly execute this Rust binary as a Minecraft version**. A separate experimental Java bootstrap/profile may be developed later, after the native client supports a real game session. Do not modify the original TLauncher version or pass session tokens on the command line. This project neither contains nor redistributes the TLauncher executable, Minecraft JAR, Mojang assets, or user credentials.

## Milestones

- [x] Packet framing and VarInt basics; status/pong decoding with unit tests
- [ ] Login/configuration state machine, authentication and encryption
- [ ] Resource loading, chunk parsing and rendering
- [ ] Game input, physics and world interactions
- [ ] Standalone client interoperability tests with vanilla server
- [ ] Optional TLauncher-compatible bootstrap integration

The matching protocol version is necessary but **not sufficient** for multiplayer compatibility. Implementing a complete game client is a major project.
