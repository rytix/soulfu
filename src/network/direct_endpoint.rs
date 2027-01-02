// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Explicit opt-in direct host configuration. It never discovers addresses,
//! edits the router or changes the firewall. Local QA remains the default.
use std::{io,net::{IpAddr,SocketAddr}};
use super::compact_invite;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct DirectEndpoint{pub bind:SocketAddr,pub advertised:SocketAddr}

fn private_v4(o:[u8;4])->bool{
    o[0]==10||o[0]==172&&(16..=31).contains(&o[1])||o[0]==192&&o[1]==168
}
fn public_ip(ip:IpAddr)->bool{
    match ip{
        IpAddr::V4(a)=>{
            let o=a.octets();
            !private_v4(o)&&!(o[0]==0||o[0]==127||o[0]>=224||
                o[0]==100&&(64..=127).contains(&o[1])||
                o[0]==169&&o[1]==254||
                o[0]==192&&((o[1]==0&&(o[2]==0||o[2]==2))||(o[1]==88&&o[2]==99))||
                o[0]==198&&(o[1]==18||o[1]==19||o[1]==51&&o[2]==100)||
                o[0]==203&&o[1]==0&&o[2]==113)
        },
        IpAddr::V6(a)=>{
            let s=a.segments();
            s[0]&0xe000==0x2000&&!(s[0]==0x2001&&(s[1]<0x0200||s[1]==0x0db8))&&!(s[0]==0x3fff&&s[1]&0xf000==0)
        },
    }
}
fn public_endpoint(a:SocketAddr)->bool{
    compact_invite::valid_address(a)&&a.port()>=1024&&public_ip(a.ip())
}
impl DirectEndpoint{
    fn parse(bind:&str,advertised:&str)->Option<Self>{
        if bind.len()>64||advertised.len()>64{return None;}
        let bind:SocketAddr=bind.parse().ok()?;let advertised:SocketAddr=advertised.parse().ok()?;
        if !compact_invite::valid_address(bind)||!public_endpoint(advertised)||bind.port()!=advertised.port(){return None;}
        match (bind.ip(),advertised.ip()){
            (IpAddr::V4(b),IpAddr::V4(a)) if private_v4(b.octets())||b==a=>{},
            (IpAddr::V6(b),IpAddr::V6(a)) if b==a=>{},
            _=>return None,
        }
        Some(Self{bind,advertised})
    }
    pub(super) fn from_env()->io::Result<Option<Self>>{
        if !direct_enabled(){return Ok(None);}
        let read=|name|std::env::var(name).map_err(|_|io::Error::new(io::ErrorKind::InvalidInput,"direct host endpoint not configured"));
        let bind=read("SOULFU_COOP_BIND")?;let advertised=read("SOULFU_COOP_ADVERTISE")?;
        Self::parse(&bind,&advertised).map(Some).ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"invalid direct host endpoint"))
    }
}
pub(super) fn direct_enabled()->bool{
    std::env::var_os("SOULFU_COOP_DIRECT").as_deref()==Some(std::ffi::OsStr::new("1"))
}
pub(super) fn invitation_allowed(text:&str,direct:bool)->bool{
    compact_invite::parse(text).is_some_and(|(address,_)|if direct{public_endpoint(address)}else{address.ip().is_loopback()})
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn direct_configuration_is_explicit_and_rejects_unsafe_endpoints(){
        assert!(DirectEndpoint::parse("192.168.1.10:42773","8.8.8.8:42773").is_some());
        assert!(DirectEndpoint::parse("[2606:4700::1111]:42773","[2606:4700::1111]:42773").is_some());
        for (bind,advertised) in [
            ("0.0.0.0:42773","8.8.8.8:42773"),
            ("127.0.0.1:42773","8.8.8.8:42773"),
            ("192.168.1.10:42773","100.64.1.1:42773"),
            ("192.168.1.10:42773","192.168.1.11:42773"),
            ("192.168.1.10:42773","8.8.8.8:42774"),
            ("192.168.1.10:80","8.8.8.8:80"),
            ("192.168.1.10:42773","192.0.2.8:42773"),
            ("[fe80::1]:42773","[fe80::1]:42773"),
            ("[2606:4700::1111]:42773","[2606:4700::1001]:42773"),
        ]{assert!(DirectEndpoint::parse(bind,advertised).is_none());}
        let invite=|s:&str|compact_invite::format(s.parse().unwrap(),&[1;48]).unwrap();
        assert!(invitation_allowed(&invite("127.0.0.1:42773"),false));
        assert!(!invitation_allowed(&invite("8.8.8.8:42773"),false));
        assert!(invitation_allowed(&invite("8.8.8.8:42773"),true));
        assert!(!invitation_allowed(&invite("127.0.0.1:42773"),true));
        assert!(!invitation_allowed(&invite("169.254.1.2:42773"),true));
        assert!(!invitation_allowed(&invite("[::ffff:127.0.0.1]:42773"),true));
    }
}
