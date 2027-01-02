// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Compact RFC 4648 URL-safe text for one endpoint and its opaque credential.
//! This is encoding, not cryptography; the TLS module authenticates credentials.
use std::net::{IpAddr,Ipv4Addr,Ipv6Addr,SocketAddr,SocketAddrV4,SocketAddrV6};
const PREFIX:&str="SF6-";
const ALPHABET:&[u8;64]=b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
pub(super) const CREDENTIAL_BYTES:usize=48;
pub(super) const MAX_CODE:usize=94;
pub(super) fn encode(bytes:&[u8])->String{
    let mut out=String::with_capacity((bytes.len()*4).div_ceil(3));
    let mut bits=0u32;let mut count=0;
    for &byte in bytes{
        bits=(bits<<8)|u32::from(byte);count+=8;
        while count>=6{count-=6;out.push(ALPHABET[((bits>>count)&63)as usize]as char);}
    }
    if count>0{out.push(ALPHABET[((bits<<(6-count))&63)as usize]as char);}
    out
}
pub(super) fn decode(text:&str)->Option<Vec<u8>>{
    if text.len()%4==1{return None;}
    let mut result=Vec::with_capacity(text.len()*3/4);
    let mut bits=0u32;let mut count=0;
    for byte in text.bytes(){
        let digit=ALPHABET.iter().position(|&x|x==byte)? as u32;
        bits=(bits<<6)|digit;count+=6;
        if count>=8{count-=8;result.push((bits>>count)as u8);}
    }
    if count>0&&bits&((1<<count)-1)!=0{return None;}
    Some(result)
}
pub(super) fn valid_address(addr:SocketAddr)->bool{
    addr.port()!=0&&!addr.ip().is_unspecified()&&!addr.ip().is_multicast()&&
    !matches!(addr.ip(),IpAddr::V4(a) if a.is_broadcast())&&
    !matches!(addr,SocketAddr::V6(a) if a.scope_id()!=0||a.flowinfo()!=0)
}
pub(super) fn format(addr:SocketAddr,credential:&[u8;CREDENTIAL_BYTES])->Option<String>{
    if !valid_address(addr){return None;}
    let mut bytes=Vec::with_capacity(67);
    match addr.ip(){
        IpAddr::V4(ip)=>{bytes.push(4);bytes.extend(ip.octets());}
        IpAddr::V6(ip)=>{bytes.push(6);bytes.extend(ip.octets());}
    }
    bytes.extend(addr.port().to_be_bytes());bytes.extend(credential);
    Some(format!("{PREFIX}{}",encode(&bytes)))
}
pub(super) fn parse(text:&str)->Option<(SocketAddr,[u8;CREDENTIAL_BYTES])>{
    let text=text.trim();
    if text.len()>MAX_CODE{return None;}
    let raw=decode(text.strip_prefix(PREFIX)?)?;
    let (addr,offset)=match (raw.first()?,raw.len()){
        (4,55)=>(SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::from(<[u8;4]>::try_from(&raw[1..5]).ok()?),u16::from_be_bytes(raw[5..7].try_into().ok()?))),7),
        (6,67)=>(SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::from(<[u8;16]>::try_from(&raw[1..17]).ok()?),u16::from_be_bytes(raw[17..19].try_into().ok()?),0,0)),19),
        _=>return None,
    };
    if !valid_address(addr){return None;}
    Some((addr,raw[offset..].try_into().ok()?))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn compact_invitation_roundtrip_is_bounded_and_canonical(){
        for (data,expected) in [(b"".as_slice(),""),(b"f","Zg"),(b"fo","Zm8"),(b"foo","Zm9v"),(&[251,255],"-_8")]{
            assert_eq!(encode(data),expected);assert_eq!(decode(expected).unwrap(),data);
        }
        assert!(decode("Zh").is_none());assert!(decode("Zm9").is_none());assert!(decode("Zg=").is_none());
        let credential=std::array::from_fn(|i|i as u8);
        for (address,length) in [("127.0.0.1:34567",78),("[::1]:34567",94)]{
            let addr=address.parse().unwrap();let code=format(addr,&credential).unwrap();
            assert_eq!(code.len(),length);assert_eq!(parse(&code),Some((addr,credential)));
            assert!(parse(&code[..code.len()-1]).is_none());
            assert!(parse(&format!("{code}A")).is_none());
        }
        assert!(format("0.0.0.0:34567".parse().unwrap(),&credential).is_none());
        assert!(format("127.0.0.1:0".parse().unwrap(),&credential).is_none());
        assert!(parse(&"a".repeat(MAX_CODE+1)).is_none());
        println!("IPv4 invitation: 78 characters; IPv6 invitation: 94 characters");
    }
}
