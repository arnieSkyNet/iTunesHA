use std::ffi::{CString, c_char, c_void};
use std::io::{BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::process::Command;
use std::time::{Duration, Instant};

use crate::dacp::{Credential, valid_host};

// Legacy Remote pairing uses MD5 over exactly 24 bytes. RFC 1321 defines the
// padding and compression function. This digest is only for interoperability.
fn challenge(guid: &str, pin: &str) -> String {
    const SHIFTS: [[u32; 4]; 4] = [
        [7, 12, 17, 22],
        [5, 9, 14, 20],
        [4, 11, 16, 23],
        [6, 10, 15, 21],
    ];
    const CONSTANTS: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];
    let mut block = [0; 64];
    block[..16].copy_from_slice(guid.as_bytes());
    for (index, digit) in pin.bytes().enumerate() {
        block[16 + index * 2] = digit;
    }
    block[24] = 0x80;
    block[56] = 192;
    let words: Vec<_> = block
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_le_bytes(*word))
        .collect();
    let initial = [0x67452301u32, 0xefcdab89, 0x98badcfe, 0x10325476];
    let [mut a, mut b, mut c, mut d] = initial;
    for (index, constant) in CONSTANTS.into_iter().enumerate() {
        let round = index / 16;
        let (function, word) = match round {
            0 => ((b & c) | (!b & d), index),
            1 => ((d & b) | (!d & c), (5 * index + 1) % 16),
            2 => (b ^ c ^ d, (3 * index + 5) % 16),
            _ => (c ^ (b | !d), 7 * index % 16),
        };
        let rotated = a
            .wrapping_add(function)
            .wrapping_add(constant)
            .wrapping_add(words[word])
            .rotate_left(SHIFTS[round][index % 4]);
        [a, b, c, d] = [d, b.wrapping_add(rotated), b, c];
    }
    initial
        .into_iter()
        .zip([a, b, c, d])
        .flat_map(|(start, end)| start.wrapping_add(end).to_le_bytes())
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

type Service = *mut c_void;
type Deallocate = unsafe extern "system" fn(Service);
type Register = unsafe extern "system" fn(
    *mut Service,
    u32,
    u32,
    *const c_char,
    *const c_char,
    *const c_char,
    *const c_char,
    u16,
    u16,
    *const c_void,
    Option<
        unsafe extern "system" fn(
            Service,
            u32,
            i32,
            *const c_char,
            *const c_char,
            *const c_char,
            *mut c_void,
        ),
    >,
    *mut c_void,
) -> i32;

struct Advertisement {
    service: Service,
    deallocate: Deallocate,
    _library: libloading::Library,
}

impl Drop for Advertisement {
    fn drop(&mut self) {
        // SAFETY: The service and its library remain live until drop.
        unsafe { (self.deallocate)(self.service) }
    }
}

impl Advertisement {
    fn start(name: &str, guid: &str, port: u16) -> Result<Self, String> {
        #[cfg(target_os = "macos")]
        let path = std::path::PathBuf::from("/usr/lib/libSystem.B.dylib");
        #[cfg(target_os = "linux")]
        let path = std::path::PathBuf::from("libdns_sd.so.1");
        #[cfg(windows)]
        let path = std::env::var_os("SystemRoot")
            .map(std::path::PathBuf::from)
            .filter(|path| path.is_absolute())
            .ok_or("Cannot locate Windows system libraries.")?
            .join("System32")
            .join("dnssd.dll");
        #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
        let path = std::path::PathBuf::from("libdns_sd.so");
        let name = CString::new(name).map_err(|_| "Invalid Remote service name.")?;
        let pair = format!("Pair={guid}");
        let mut txt = Vec::new();
        for entry in [
            "DvTy=iPod",
            "RemN=Remote",
            "txtvers=1",
            "RemV=10000",
            "DvNm=iTunesHA",
            &pair,
        ] {
            txt.push(entry.len() as u8);
            txt.extend_from_slice(entry.as_bytes());
        }
        // SAFETY: Load the installed DNS-SD provider and use its documented C ABI.
        // Input strings and TXT data are valid throughout DNSServiceRegister.
        unsafe {
            let library = libloading::Library::new(path).map_err(
                |_| "DNS-SD provider unavailable. Install Bonjour or Avahi DNS-SD compatibility.",
            )?;
            let register = library
                .get::<Register>(b"DNSServiceRegister\0")
                .map_err(|_| "DNS-SD registration is unavailable.")?;
            let deallocate = *library
                .get::<Deallocate>(b"DNSServiceRefDeallocate\0")
                .map_err(|_| "DNS-SD cleanup is unavailable.")?;
            let mut service = std::ptr::null_mut();
            let status = register(
                &mut service,
                0,
                0,
                name.as_ptr(),
                c"_touch-remote._tcp".as_ptr(),
                c"local.".as_ptr(),
                std::ptr::null(),
                port.to_be(),
                txt.len() as u16,
                txt.as_ptr().cast(),
                None,
                std::ptr::null_mut(),
            );
            if status != 0 || service.is_null() {
                return Err(format!("DNS-SD registration failed ({status})."));
            }
            Ok(Self {
                service,
                deallocate,
                _library: library,
            })
        }
    }
}

fn tag(kind: &[u8; 4], bytes: &[u8]) -> Vec<u8> {
    let mut output = kind.to_vec();
    output.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
    output.extend_from_slice(bytes);
    output
}

fn reply(mut stream: TcpStream, expected: &str, guid: &[u8]) -> Result<bool, std::io::Error> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut reader = BufReader::new(&stream);
    let mut line = Vec::new();
    for _ in 0..2048 {
        use std::io::Read;
        if Instant::now() >= deadline {
            return Ok(false);
        }
        let mut byte = [0];
        reader.read_exact(&mut byte)?;
        if byte[0] == b'\n' {
            break;
        }
        line.push(byte[0]);
    }
    let request = std::str::from_utf8(&line).unwrap_or_default();
    let supplied = request
        .strip_prefix("GET /pair?")
        .and_then(|query| query.split_ascii_whitespace().next())
        .and_then(|query| {
            query
                .split('&')
                .find_map(|part| part.strip_prefix("pairingcode="))
        })
        .unwrap_or_default();
    let valid = supplied.len() == expected.len()
        && supplied
            .bytes()
            .zip(expected.bytes())
            .fold(0, |difference, (left, right)| {
                difference | (left.to_ascii_lowercase() ^ right)
            })
            == 0;
    if !valid {
        stream.write_all(
            b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        )?;
        return Ok(false);
    }
    let mut record = tag(b"cmpg", guid);
    record.extend(tag(b"cmnm", b"iTunesHA"));
    record.extend(tag(b"cmty", b"iPhone"));
    let body = tag(b"cmpa", &record);
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: application/x-dmap-tagged\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(&body)?;
    Ok(true)
}

pub fn pair(host: &str, port: u16) -> Result<(), String> {
    if !valid_host(host) || port == 0 {
        return Err("Supply a valid iTunes hostname and optional port.".into());
    }
    let hosts: Vec<SocketAddr> = (host, port)
        .to_socket_addrs()
        .map_err(|_| "Cannot resolve iTunes hostname.")?
        .filter(SocketAddr::is_ipv4)
        .collect();
    let remote = hosts
        .first()
        .ok_or("PIN pairing needs a reachable IPv4 iTunes host.")?;
    let directory = crate::dacp::profile()?;
    let _lock = crate::dacp::lock(&directory)?;
    if crate::dacp::configured() {
        return Err("This profile already has a DACP pairing.".into());
    }
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|_| "Cannot open pairing socket.")?;
    socket
        .connect(remote)
        .map_err(|_| "Cannot find the local route to iTunes.")?;
    let address = socket
        .local_addr()
        .map_err(|_| "Cannot find the local pairing address.")?;
    let listener =
        TcpListener::bind((address.ip(), 0)).map_err(|_| "Cannot start pairing listener.")?;
    listener
        .set_nonblocking(true)
        .map_err(|_| "Cannot configure pairing listener.")?;
    let mut random = [0u8; 16];
    getrandom::fill(&mut random).map_err(|_| "System randomness unavailable.")?;
    let guid = format!(
        "{:016X}",
        u64::from_be_bytes(random[..8].try_into().unwrap())
    );
    let mut pin_value = u32::from_be_bytes(random[8..12].try_into().unwrap());
    while pin_value >= u32::MAX - u32::MAX % 10000 {
        getrandom::fill(&mut random[8..12]).map_err(|_| "System randomness unavailable.")?;
        pin_value = u32::from_be_bytes(random[8..12].try_into().unwrap());
    }
    let pin = format!("{:04}", pin_value % 10000);
    let credential = Credential {
        host: host.into(),
        port,
        pairing_guid: guid,
    };
    let expected = challenge(&credential.pairing_guid, &pin);
    let service_name = format!(
        "{:040}",
        u64::from_be_bytes(random[8..].try_into().unwrap())
    );
    let _advertisement = Advertisement::start(
        &service_name,
        &credential.pairing_guid,
        listener
            .local_addr()
            .map_err(|_| "Cannot read pairing port.")?
            .port(),
    )?;
    eprintln!("In iTunes, select iTunesHA under Devices or Remotes and enter PIN {pin}.");
    let deadline = Instant::now() + Duration::from_secs(180);
    let mut rejected = 0;
    while Instant::now() < deadline {
        match listener.accept() {
            Ok((stream, peer)) if hosts.iter().any(|host| host.ip() == peer.ip()) => {
                if reply(stream, &expected, &random[..8]).unwrap_or(false) {
                    credential.save(&directory, true)?;
                    eprintln!("DACP pairing verified and saved.");
                    return Ok(());
                }
                rejected += 1;
                if rejected >= 8 {
                    return Err("Too many rejected PIN callbacks. Start a new pairing.".into());
                }
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(_) => return Err("Pairing listener failed.".into()),
        }
    }
    Err("Pairing expired without an authorised callback.".into())
}

pub fn discover() -> Result<(), String> {
    #[cfg(target_os = "linux")]
    let mut command = {
        let mut command = Command::new("avahi-browse");
        command.args(["--resolve", "--terminate", "_touch-able._tcp"]);
        command
    };
    #[cfg(not(target_os = "linux"))]
    let mut command = {
        let mut command = Command::new("dns-sd");
        command.args(["-Z", "_touch-able._tcp", "local."]);
        command
    };
    let mut child = command
        .spawn()
        .map_err(|_| "Could not start the system DNS-SD browser.")?;
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if let Some(status) = child.try_wait().map_err(|_| "DNS-SD browser failed.")? {
            return if status.success() {
                Ok(())
            } else {
                Err("DNS-SD browser failed.".into())
            };
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = child.kill();
    child
        .wait()
        .map_err(|_| "Could not stop the DNS-SD browser.")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn callback_returns_credential_only_for_matching_pin_digest() {
        use super::*;
        use std::io::Read;

        let listener = TcpListener::bind(("localhost", 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let guid = 1_u64.to_be_bytes();
        let expected = challenge("0000000000000001", "0123");
        for (digest, accepted) in [("incorrect", false), (expected.as_str(), true)] {
            let mut client = TcpStream::connect(address).unwrap();
            write!(client, "GET /pair?pairingcode={digest} HTTP/1.1\r\n\r\n").unwrap();
            let (stream, _) = listener.accept().unwrap();
            assert_eq!(reply(stream, &expected, &guid).unwrap(), accepted);
            let mut response = Vec::new();
            client.read_to_end(&mut response).unwrap();
            assert_eq!(response.starts_with(b"HTTP/1.1 200 "), accepted);
            assert_eq!(response.windows(4).any(|part| part == b"cmpg"), accepted);
        }
    }

    #[test]
    fn legacy_pairing_digest() {
        assert_eq!(
            super::challenge("0123456789ABCDEF", "1234"),
            "83f129809a2fa44fb0b2196f9f58e097"
        );
    }
}
