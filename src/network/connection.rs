// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The line to the other computers.

use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, ToSocketAddrs, UdpSocket};

const MAX_PACKET_SIZE: usize = 8192;

pub struct Connection {
    socket: UdpSocket,
}

impl Connection {
    pub fn open(address: SocketAddrV4) -> io::Result<Self> {
        let socket = UdpSocket::bind(address)?;
        socket.set_nonblocking(true)?;
        Ok(Connection { socket })
    }

    /// The next packet that is waiting, if there's one, and who it comes from.
    pub fn receive(&self) -> Option<(Vec<u8>, Ipv4Addr)> {
        let mut packet = vec![0; MAX_PACKET_SIZE];
        let Ok((size, SocketAddr::V4(sender))) = self.socket.recv_from(&mut packet) else { return None };
        packet.truncate(size);
        Some((packet, *sender.ip()))
    }

    pub fn send(&self, packet: &[u8], to: SocketAddrV4) -> io::Result<()> {
        self.socket.send_to(packet, to).map(|_| ())
    }
}

/// Finds a computer by its name, or by an address like "192.168.0.12".
pub fn find_computer(name: &str) -> Option<Ipv4Addr> {
    (name, 0).to_socket_addrs().ok()?.find_map(|address| match address.ip() {
        IpAddr::V4(ip) => Some(ip),
        IpAddr::V6(_) => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Only this computer can send something there, and the system chooses the number of the port.
    fn open() -> (Connection, SocketAddrV4) {
        let connection = Connection::open(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0)).unwrap();
        let Ok(SocketAddr::V4(address)) = connection.socket.local_addr() else { panic!("no address") };
        (connection, address)
    }

    #[test]
    fn packets_arrive() {
        let ((from, _), (to, address)) = (open(), open());
        assert!(to.receive().is_none());
        from.send(b"Hello", address).unwrap();
        let start = Instant::now();
        let packet = loop {
            match to.receive() {
                None if start.elapsed() < Duration::from_secs(5) => std::thread::sleep(Duration::from_millis(1)),
                packet => break packet,
            }
        };
        assert_eq!(packet, Some((b"Hello".to_vec(), Ipv4Addr::LOCALHOST)));
        assert!(to.receive().is_none());
    }

    #[test]
    fn addresses_are_found() {
        assert_eq!(find_computer("192.168.0.12"), Some(Ipv4Addr::new(192, 168, 0, 12)));
    }
}
