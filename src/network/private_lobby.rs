// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Private lobby admission after transport authentication. This module does not
//! perform authentication, generate a key, bind a port or trust an offer's identity.
#![allow(dead_code)]
const PROTOCOL:u16=8;
pub(super) const HELLO_LEN:usize=91;
pub(super) const PROFILE_BYTES:usize=20;

/// A native character creation recipe, not guest-supplied statistics.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct HeroProfile{
    pub seed:u8,pub colors:[u8;2],pub name:[u8;16],
}
impl HeroProfile{
    pub(super) fn new(seed:u8,colors:[u8;2],name:&[u8])->Option<Self>{
        if name.len()>15||name.is_empty()||name.first()==Some(&b' ')||name.last()==Some(&b' ')||
            !name.iter().all(|&b|b.is_ascii_alphabetic()||matches!(b,b' '|b'-'|b'\'')){return None;}
        let mut stored=[0;16];stored[..name.len()].copy_from_slice(name);
        Some(Self{seed,colors,name:stored})
    }
    pub(super) fn encode(profile:Option<Self>)->[u8;PROFILE_BYTES]{
        let mut out=[0;PROFILE_BYTES];
        if let Some(p)=profile{out[..4].copy_from_slice(&[1,p.seed,p.colors[0],p.colors[1]]);out[4..].copy_from_slice(&p.name);}
        out
    }
    pub(super) fn decode(b:[u8;PROFILE_BYTES])->Option<Option<Self>>{
        if b==[0;PROFILE_BYTES]{return Some(None);}
        if b[0]!=1{return None;}
        let name=&b[4..];let end=name.iter().position(|&v|v==0)?;
        if name[end..].iter().any(|&v|v!=0){return None;}
        Some(Some(Self::new(b[1],[b[2],b[3]],&name[..end])?))
    }
}

#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub(super) struct BuildIdentity {pub(super) executable:[u8;32],pub(super) archive:[u8;32]}
#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub(super) struct Hello {protocol:u16,identity:BuildIdentity,class:u8,profile:Option<HeroProfile>}
impl Hello{
    pub(super) fn new(identity:BuildIdentity)->Self{Self{protocol:PROTOCOL,identity,class:0,profile:None}}
    pub(super) fn selected(identity:BuildIdentity,class:u8)->Option<Self>{Self::custom(identity,class,None)}
    pub(super) fn custom(identity:BuildIdentity,class:u8,profile:Option<HeroProfile>)->Option<Self>{
        (class<=8&&HeroProfile::decode(HeroProfile::encode(profile))==Some(profile)).then_some(Self{protocol:PROTOCOL,identity,class,profile})
    }
    pub(super) fn encode(self)->[u8;HELLO_LEN]{
        let mut b=[0;HELLO_LEN];b[..4].copy_from_slice(b"SFL3");
        b[4..6].copy_from_slice(&self.protocol.to_le_bytes());
        b[6..38].copy_from_slice(&self.identity.executable);b[38..70].copy_from_slice(&self.identity.archive);b[70]=self.class;b[71..].copy_from_slice(&HeroProfile::encode(self.profile));b
    }
    pub(super) fn decode(b:&[u8])->Option<Self>{
        if b.len()!=HELLO_LEN||b.get(..4)?!=b"SFL3"||b[70]>8{return None;}
        Some(Self{protocol:u16::from_le_bytes(b[4..6].try_into().ok()?),
            identity:BuildIdentity{executable:b[6..38].try_into().ok()?,archive:b[38..70].try_into().ok()?},class:b[70],profile:HeroProfile::decode(b[71..].try_into().ok()?)?})
    }
}

/// Proof of identity is supplied by the eventual authenticated TLS connection,
/// not serialized by Hello. No production constructor exists until that layer.
#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub(super) struct AuthenticatedPeer([u8;32]);
impl AuthenticatedPeer {
    pub(super) fn from_verified_invitation(identity:[u8;32])->Self{Self(identity)}
}
#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub(super) struct Admission {pub(super) player:usize,pub(super) generation:u64,pub(super) class:u8,pub(super) profile:Option<HeroProfile>}
#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub(super) enum Denied {Incompatible,Full,AlreadyConnected,Exhausted}
#[derive(Clone,Copy)]
struct Reservation{peer:AuthenticatedPeer,generation:u64,connected:bool,class:u8,profile:Option<HeroProfile>}
pub(super) struct Lobby{
    identity:BuildIdentity,
    generation:u64,
    guest:Option<Reservation>,
}
impl Lobby{
    pub(super) fn new(identity:BuildIdentity)->Self{Self{identity,generation:0,guest:None}}
    pub(super) fn admit(&mut self,peer:AuthenticatedPeer,hello:Hello)->Result<Admission,Denied>{
        if hello.protocol!=PROTOCOL||hello.identity!=self.identity||hello.class>8{return Err(Denied::Incompatible);}
        if let Some(old)=self.guest{
            if old.peer!=peer{return Err(Denied::Full);}
            if old.connected{return Err(Denied::AlreadyConnected);}
        }
        let generation=self.generation.checked_add(1).ok_or(Denied::Exhausted)?;
        self.generation=generation;
        let class=self.guest.map_or(hello.class,|old|old.class);let profile=self.guest.map_or(hello.profile,|old|old.profile);
        self.guest=Some(Reservation{peer,generation,connected:true,class,profile});
        Ok(Admission{player:1,generation,class,profile})
    }
    pub(super) fn disconnect(&mut self,peer:AuthenticatedPeer,generation:u64)->bool{
        let Some(old)=self.guest.as_mut()else{return false;};
        if old.peer!=peer||old.generation!=generation||!old.connected{return false;}
        old.connected=false;true
    }
    /// Only host UI decides to release the reserved hero for another person.
    pub(super) fn clear_reservation(&mut self){self.guest=None;}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn profile_codec_rejects_invalid_names_and_retains_original_on_reconnect(){
        let identity=BuildIdentity{executable:[1;32],archive:[2;32]};
        let profile=HeroProfile::new(37,[16,143],b"Jester").unwrap();
        let hello=Hello::custom(identity,7,Some(profile)).unwrap();
        assert_eq!(Hello::decode(&hello.encode()),Some(hello));
        assert!(HeroProfile::new(1,[0;2],b"Bad123").is_none());
        assert!(HeroProfile::new(1,[0;2],b"").is_none());
        let mut bytes=hello.encode();bytes[90]=b'a';assert!(Hello::decode(&bytes).is_none());
        let mut lobby=Lobby::new(identity);let peer=AuthenticatedPeer([4;32]);
        let first=lobby.admit(peer,hello).unwrap();assert_eq!(first.profile,Some(profile));
        assert!(lobby.disconnect(peer,first.generation));
        let re=lobby.admit(peer,Hello::selected(identity,3).unwrap()).unwrap();
        assert_eq!((re.class,re.profile),(7,Some(profile)));
    }
    #[test]
    fn private_lobby_exact_build_and_reconnect_generation(){
        let identity=BuildIdentity{executable:[1;32],archive:[2;32]};
        let mut lobby=Lobby::new(identity);
        let offer=Hello::new(identity);let bytes=offer.encode();
        for n in 0..HELLO_LEN{assert!(Hello::decode(&bytes[..n]).is_none());}
        assert_eq!(Hello::decode(&bytes),Some(offer));
        let mut other=offer;other.identity.archive[0]=3;
        let a=AuthenticatedPeer([4;32]);let b=AuthenticatedPeer([5;32]);
        assert_eq!(lobby.admit(a,other),Err(Denied::Incompatible));
        let first=lobby.admit(a,offer).unwrap();assert_eq!(first.player,1);
        assert_eq!(lobby.admit(a,offer),Err(Denied::AlreadyConnected));
        assert_eq!(lobby.admit(b,offer),Err(Denied::Full));
        assert!(!lobby.disconnect(b,first.generation));
        assert!(lobby.disconnect(a,first.generation));
        // Disconnected peer's hero remains reserved; strangers cannot claim it.
        assert_eq!(lobby.admit(b,offer),Err(Denied::Full));
        let resumed=lobby.admit(a,offer).unwrap();assert_eq!(resumed.player,first.player);
        assert!(resumed.generation>first.generation);
        assert!(!lobby.disconnect(a,first.generation));
        lobby.clear_reservation();
        let next=lobby.admit(b,offer).unwrap();assert!(next.generation>resumed.generation);
    }
}