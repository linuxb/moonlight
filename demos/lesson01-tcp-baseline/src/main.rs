use std::env;
use std::fs::File;
use std::io::{self, BufWriter, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::ExitCode;
use std::time::Instant;

const DEFAULT_ADDR: &str = "10.77.0.1:7400";
const DEFAULT_CONNECTIONS: usize = 2;
const DEFAULT_ROUNDS: usize = 10_000;
const DEFAULT_WARMUP: usize = 200;
const DEFAULT_PAYLOAD: usize = 64;
const MAX_PAYLOAD: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug)]
enum WriteMode {
    Split,
    Coalesced,
}

impl WriteMode {
    fn label(self) -> &'static str {
        match self {
            Self::Split => "split",
            Self::Coalesced => "coalesced",
        }
    }
}

fn parse_write_mode(value: Option<String>) -> Result<WriteMode, String> {
    match value.as_deref() {
        Some("split") => Ok(WriteMode::Split),
        Some("coalesced") => Ok(WriteMode::Coalesced),
        _ => Err("--write-mode must be split or coalesced".to_owned()),
    }
}

#[derive(Debug)]
enum Command {
    Server {
        bind: String,
        connections: usize,
        write_mode: WriteMode,
    },
    Client {
        server: String,
        rounds: usize,
        warmup: usize,
        payload: usize,
        nodelay: bool,
        write_mode: WriteMode,
        samples: Option<String>,
    },
}

fn usage() -> &'static str {
    "Usage:
  tcp-baseline server [--bind IP:PORT] [--connections N] [--write-mode split|coalesced]
  tcp-baseline client [--server IP:PORT] [--rounds N] [--warmup N]
                      [--payload BYTES] [--nodelay true|false]
                      [--write-mode split|coalesced] [--samples CSV_PATH]"
}

fn parse_usize(flag: &str, value: Option<String>) -> Result<usize, String> {
    let value = value.ok_or_else(|| format!("missing value for {flag}"))?;
    value
        .parse::<usize>()
        .map_err(|_| format!("invalid integer for {flag}: {value}"))
}

fn parse_bool(flag: &str, value: Option<String>) -> Result<bool, String> {
    let value = value.ok_or_else(|| format!("missing value for {flag}"))?;
    match value.as_str() {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(format!("invalid boolean for {flag}: {value}")),
    }
}

fn parse_args() -> Result<Command, String> {
    let mut args = env::args().skip(1);
    let role = args.next().ok_or_else(|| usage().to_owned())?;

    match role.as_str() {
        "server" => {
            let mut bind = DEFAULT_ADDR.to_owned();
            let mut connections = DEFAULT_CONNECTIONS;
            let mut write_mode = WriteMode::Split;
            while let Some(flag) = args.next() {
                match flag.as_str() {
                    "--bind" => {
                        bind = args
                            .next()
                            .ok_or_else(|| "missing value for --bind".to_owned())?
                    }
                    "--write-mode" => write_mode = parse_write_mode(args.next())?,
                    "--connections" => {
                        connections = parse_usize(&flag, args.next())?;
                    }
                    _ => return Err(format!("unknown server argument: {flag}\n{}", usage())),
                }
            }
            if connections == 0 {
                return Err("--connections must be greater than zero".to_owned());
            }
            Ok(Command::Server {
                bind,
                connections,
                write_mode,
            })
        }
        "client" => {
            let mut server = DEFAULT_ADDR.to_owned();
            let mut rounds = DEFAULT_ROUNDS;
            let mut warmup = DEFAULT_WARMUP;
            let mut payload = DEFAULT_PAYLOAD;
            let mut nodelay = true;
            let mut write_mode = WriteMode::Split;
            let mut samples = None;
            while let Some(flag) = args.next() {
                match flag.as_str() {
                    "--server" => {
                        server = args
                            .next()
                            .ok_or_else(|| "missing value for --server".to_owned())?
                    }
                    "--rounds" => rounds = parse_usize(&flag, args.next())?,
                    "--warmup" => warmup = parse_usize(&flag, args.next())?,
                    "--payload" => payload = parse_usize(&flag, args.next())?,
                    "--nodelay" => nodelay = parse_bool(&flag, args.next())?,
                    "--write-mode" => write_mode = parse_write_mode(args.next())?,
                    "--samples" => {
                        samples = Some(args.next().ok_or("missing value for --samples")?)
                    }
                    _ => return Err(format!("unknown client argument: {flag}\n{}", usage())),
                }
            }
            if rounds == 0 {
                return Err("--rounds must be greater than zero".to_owned());
            }
            if payload == 0 || payload > MAX_PAYLOAD {
                return Err(format!("--payload must be in 1..={MAX_PAYLOAD}"));
            }
            Ok(Command::Client {
                server,
                rounds,
                warmup,
                payload,
                nodelay,
                write_mode,
                samples,
            })
        }
        _ => Err(format!("unknown role: {role}\n{}", usage())),
    }
}

fn write_frame(
    stream: &mut TcpStream,
    payload: &[u8],
    mode: WriteMode,
    scratch: &mut Vec<u8>,
) -> io::Result<()> {
    let len = u32::try_from(payload.len())
        .map_err(|_| io::Error::new(ErrorKind::InvalidInput, "payload exceeds u32"))?;
    match mode {
        WriteMode::Split => {
            stream.write_all(&len.to_be_bytes())?;
            stream.write_all(payload)?;
        }
        WriteMode::Coalesced => {
            // Reuse the buffer; the extra copy is part of this experiment's cost.
            scratch.clear();
            scratch.extend_from_slice(&len.to_be_bytes());
            scratch.extend_from_slice(payload);
            stream.write_all(scratch)?;
        }
    }
    Ok(())
}

fn read_frame(stream: &mut TcpStream, payload: &mut Vec<u8>) -> io::Result<bool> {
    let mut header = [0_u8; 4];
    match stream.read_exact(&mut header) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::UnexpectedEof => return Ok(false),
        Err(error) => return Err(error),
    }

    let len = u32::from_be_bytes(header) as usize;
    if len > MAX_PAYLOAD {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            format!("frame length {len} exceeds limit {MAX_PAYLOAD}"),
        ));
    }
    payload.resize(len, 0);
    stream.read_exact(payload)?;
    Ok(true)
}

fn handle_connection(mut stream: TcpStream, mode: WriteMode) -> io::Result<u64> {
    stream.set_nodelay(true)?;
    let mut payload = Vec::new();
    let mut scratch = Vec::new();
    let mut frames = 0_u64;
    while read_frame(&mut stream, &mut payload)? {
        write_frame(&mut stream, &payload, mode, &mut scratch)?;
        frames += 1;
    }
    Ok(frames)
}

fn run_server(bind: &str, connections: usize, mode: WriteMode) -> io::Result<()> {
    let listener = TcpListener::bind(bind)?;
    println!("server_listening={bind}");
    println!("expected_connections={connections}");

    let mut total_frames = 0_u64;
    for index in 0..connections {
        let (stream, peer) = listener.accept()?;
        let frames = handle_connection(stream, mode)?;
        total_frames += frames;
        println!("connection={} peer={} frames={}", index + 1, peer, frames);
    }
    println!("server_total_frames={total_frames}");
    Ok(())
}

fn round_trip(
    stream: &mut TcpStream,
    request: &[u8],
    response: &mut Vec<u8>,
    mode: WriteMode,
    scratch: &mut Vec<u8>,
) -> io::Result<()> {
    write_frame(stream, request, mode, scratch)?;
    if !read_frame(stream, response)? {
        return Err(io::Error::new(
            ErrorKind::UnexpectedEof,
            "server closed before sending a response",
        ));
    }
    if response != request {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "echo response does not match request",
        ));
    }
    Ok(())
}

fn percentile(sorted: &[u128], percent: usize) -> u128 {
    let rank = ((sorted.len() - 1) * percent).div_ceil(100);
    sorted[rank]
}

fn run_client(
    server: &str,
    rounds: usize,
    warmup: usize,
    payload_size: usize,
    nodelay: bool,
    mode: WriteMode,
    samples: Option<&str>,
) -> io::Result<()> {
    let mut stream = TcpStream::connect(server)?;
    stream.set_nodelay(nodelay)?;
    stream.set_read_timeout(Some(std::time::Duration::from_secs(10)))?;
    stream.set_write_timeout(Some(std::time::Duration::from_secs(10)))?;

    let mut request = vec![0x5a_u8; payload_size];
    let mut response = Vec::with_capacity(payload_size);
    let mut scratch = Vec::with_capacity(payload_size + 4);

    for sequence in 0..warmup {
        let marker = (sequence as u64).to_be_bytes();
        let copy_len = marker.len().min(request.len());
        request[..copy_len].copy_from_slice(&marker[..copy_len]);
        round_trip(&mut stream, &request, &mut response, mode, &mut scratch)?;
    }

    let mut latencies_ns = Vec::with_capacity(rounds);
    let benchmark_start = Instant::now();
    for sequence in 0..rounds {
        let marker = (sequence as u64).to_be_bytes();
        let copy_len = marker.len().min(request.len());
        request[..copy_len].copy_from_slice(&marker[..copy_len]);

        let start = Instant::now();
        round_trip(&mut stream, &request, &mut response, mode, &mut scratch)?;
        latencies_ns.push(start.elapsed().as_nanos());
    }
    let elapsed = benchmark_start.elapsed();

    // Export after timing, before sorting: retain individual samples in run order.
    if let Some(path) = samples {
        let mut output = BufWriter::new(File::create(path)?);
        writeln!(output, "sequence,latency_ns")?;
        for (sequence, ns) in latencies_ns.iter().enumerate() {
            writeln!(output, "{sequence},{ns}")?;
        }
        output.flush()?;
    }
    latencies_ns.sort_unstable();
    let total_ns: u128 = latencies_ns.iter().sum();
    let average_us = total_ns as f64 / rounds as f64 / 1_000.0;
    let operations_per_second = rounds as f64 / elapsed.as_secs_f64();
    let application_bytes = rounds as f64 * payload_size as f64 * 2.0;
    let mib_per_second = application_bytes / elapsed.as_secs_f64() / (1024.0 * 1024.0);

    println!("server={server}");
    println!("nodelay={nodelay}");
    println!("write_mode={}", mode.label());
    println!("rounds={rounds}");
    println!("warmup={warmup}");
    println!("payload_bytes={payload_size}");
    println!("elapsed_ms={:.3}", elapsed.as_secs_f64() * 1_000.0);
    println!("throughput_ops_per_sec={operations_per_second:.2}");
    println!("application_mib_per_sec={mib_per_second:.2}");
    println!(
        "latency_us avg={average_us:.3} p50={:.3} p95={:.3} p99={:.3} max={:.3}",
        percentile(&latencies_ns, 50) as f64 / 1_000.0,
        percentile(&latencies_ns, 95) as f64 / 1_000.0,
        percentile(&latencies_ns, 99) as f64 / 1_000.0,
        latencies_ns[rounds - 1] as f64 / 1_000.0,
    );
    Ok(())
}

fn main() -> ExitCode {
    let result = match parse_args() {
        Ok(Command::Server {
            bind,
            connections,
            write_mode,
        }) => run_server(&bind, connections, write_mode),
        Ok(Command::Client {
            server,
            rounds,
            warmup,
            payload,
            nodelay,
            write_mode,
            samples,
        }) => run_client(
            &server,
            rounds,
            warmup,
            payload,
            nodelay,
            write_mode,
            samples.as_deref(),
        ),
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}
