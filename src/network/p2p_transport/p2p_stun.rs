// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Minimal RFC 8489 Binding discovery, with no game data or authentication
//! secrets sent to STUN. The caller owns the UDP socket for the future P2P
//! transport and must supply a random transaction id.
use std::{io, net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket}, time::{Duration, Instant}};
const COOKIE: [u8; 4] = [0x21,0x12,0xa4,0x42];

pub fn binding_request(id: [u8;12]) -> [u8;20] {
    let mut p=[0;20]; p[1]=1; p[4..8].copy_from_slice(&COOKIE);
    p[8..].copy_from_slice(&id); p
}
pub fn mapped_address(packet: &[u8], id: [u8;12]) -> Option<SocketAddr> {
    if packet.len()<20 || packet[..2]!=[1,1] || packet[4..8]!=COOKIE || packet[8..20]!=id { return None; }
    let len=u16::from_be_bytes([packet[2],packet[3]]) as usize;
    if len%4!=0 || len+20!=packet.len() { return None; }
    let mut pos=20;
    let mut address=None;
    while pos<packet.len() {
        let header=packet.get(pos..pos+4)?;
        let ty=u16::from_be_bytes([header[0],header[1]]);
        let n=u16::from_be_bytes([header[2],header[3]]) as usize;
        let val=packet.get(pos+4..pos+4+n)?;
        if ty==0x0020 {
            if address.is_some() || val.len()<4 || val[0]!=0 { return None; }
            let port=u16::from_be_bytes([val[2]^COOKIE[0],val[3]^COOKIE[1]]);
            if port==0 {return None;}
            let ip=match (val[1],n) {
                (1,8)=>IpAddr::V4(Ipv4Addr::new(val[4]^COOKIE[0],val[5]^COOKIE[1],val[6]^COOKIE[2],val[7]^COOKIE[3])),
                (2,20)=>{let mut octets=[0;16];for i in 0..16{ octets[i]=val[4+i]^if i<4{COOKIE[i]}else{id[i-4]}; }IpAddr::V6(Ipv6Addr::from(octets))},
                _=>return None
            };
            if ip.is_unspecified() || ip.is_multicast() {return None;}
            address=Some(SocketAddr::new(ip,port));
        }
        pos=pos.checked_add(4+(n+3)/4*4)?;
        if pos>packet.len(){return None;}
    }
    address
}
/// A single dedicated socket, before the transport takes ownership.
/// The connected endpoint must be validated by authenticated QUIC, never STUN.
pub fn discover(socket: &UdpSocket, server: SocketAddr, id: [u8;12]) -> io::Result<SocketAddr> {
    let saved=socket.read_timeout()?;
    let result=(||{
        let request=binding_request(id);
        let mut buf=[0;2048];
        for ms in [250,500,1000] {
            let until=Instant::now()+Duration::from_millis(ms);
            socket.send_to(&request,server)?;
            while let Some(left)=until.checked_duration_since(Instant::now()) {
                if left.is_zero(){break;}
                socket.set_read_timeout(Some(left))?;
                match socket.recv_from(&mut buf) {
                    Ok((n,source)) if source==server => {
                        if let Some(a)=mapped_address(&buf[..n],id){return Ok(a);}
                    },
                    Ok(_)=>{},
                    Err(e) if matches!(e.kind(),io::ErrorKind::TimedOut|io::ErrorKind::WouldBlock)=>break,
                    Err(e)=>return Err(e),
                }
            }
        }
        Err(io::Error::new(io::ErrorKind::TimedOut,"STUN discovery unavailable"))
    })();
    socket.set_read_timeout(saved)?;
    result
}

#[cfg(test)]
mod tests{
    use super::*;
    fn response(id:[u8;12],addr:SocketAddr)->Vec<u8>{
        let mut b=binding_request(id).to_vec();b[0]=1;
        let mut a=vec![0,match addr{SocketAddr::V4(_)=>1,_=>2}];
        let p=addr.port().to_be_bytes();a.extend([p[0]^COOKIE[0],p[1]^COOKIE[1]]);
        match addr.ip(){
            IpAddr::V4(i)=>for (i,v) in i.octets().iter().enumerate(){a.push(v^COOKIE[i]);},
            IpAddr::V6(i)=>for (i,v) in i.octets().iter().enumerate(){a.push(v^if i<4{COOKIE[i]}else{id[i-4]});}
        }
        b.extend([0,32,0,a.len() as u8]);b.extend(a);let n=(b.len()-20) as u16;b[2..4].copy_from_slice(&n.to_be_bytes());b
    }
    #[test]fn v4_v6_mapping_and_bad_transaction(){
        for a in ["192.0.2.1:42773","[2001:db8::1]:42773"]{
            let a=a.parse().unwrap();let id=[7;12];let b=response(id,a);
            assert_eq!(mapped_address(&b,id),Some(a));assert_eq!(mapped_address(&b,[8;12]),None);
            for n in 0..b.len(){assert_eq!(mapped_address(&b[..n],id),None);}
        }
    }
    #[test]fn malformed_attributes(){
        let id=[9;12];let mut b=response(id,"192.0.2.7:10001".parse().unwrap());b[23]=255;
        assert_eq!(mapped_address(&b,id),None);let mut b=response(id,"192.0.2.7:10001".parse().unwrap());b[25]=3;
        assert_eq!(mapped_address(&b,id),None);
    }
    #[test]fn mock_server_uses_same_udp_socket(){
        let s=UdpSocket::bind("127.0.0.1:0").unwrap();let server=s.local_addr().unwrap();
        s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();let id=[11;12];
        let expected:SocketAddr="192.0.2.8:49200".parse().unwrap();
        let handle=std::thread::spawn(move||{
            let mut p=[0;20];let(n,src)=s.recv_from(&mut p).unwrap();assert_eq!(n,20);assert_eq!(p,binding_request(id));
            s.send_to(&response(id,expected),src).unwrap();
        });
        let sock=UdpSocket::bind("127.0.0.1:0").unwrap();let before=sock.local_addr().unwrap();
        assert_eq!(discover(&sock,server,id).unwrap(),expected);assert_eq!(sock.local_addr().unwrap(),before);
        assert_eq!(sock.read_timeout().unwrap(),None);handle.join().unwrap();
    }
}
