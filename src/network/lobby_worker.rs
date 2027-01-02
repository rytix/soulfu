// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Private lobby orchestration. The caller supplies an explicitly opened
//! listener; no automatic discovery, third-party service or firewall change.
//! The textual invitation is a credential and stays out of logs.
#![allow(dead_code)]
use std::{io,net::{SocketAddr,TcpListener,TcpStream},sync::{Arc,atomic::{AtomicBool,Ordering},mpsc::{self,Receiver,SyncSender,TryRecvError}},thread,time::Duration};
use super::{private_lobby::{Admission,AuthenticatedPeer,BuildIdentity,Lobby,HeroProfile},secure_lobby::{SecureLobby,Invitation,HostStream,GuestStream,accept_guest,join_guest_profile}};
use super::compact_invite;
struct Offer{endpoint:SocketAddr,invitation:Invitation}
impl Offer{
    fn text(&self)->Option<String>{compact_invite::format(self.endpoint,&self.invitation.encode())}
    fn parse(text:&str)->Option<Self>{
        let(endpoint,bytes)=compact_invite::parse(text)?;
        Some(Self{endpoint,invitation:Invitation::decode(&bytes)?})
    }
}
pub(super) fn is_loopback_invitation(text:&str)->bool{Offer::parse(text).is_some_and(|offer|offer.endpoint.ip().is_loopback())}
pub(super) struct Admitted{
    pub(super) stream:HostStream,
    pub(super) peer:AuthenticatedPeer,
    pub(super) admission:Admission,
}
pub(super) struct LobbyAcceptor{
    invite:String,
    admitted:Receiver<Admitted>,
    disconnect:SyncSender<(AuthenticatedPeer,u64)>,
    stop:Arc<AtomicBool>,
}
impl LobbyAcceptor{
    pub(super) fn start(listener:TcpListener,advertised:SocketAddr,identity:BuildIdentity)->io::Result<Self>{
        if !compact_invite::valid_address(advertised){return Err(io::Error::new(io::ErrorKind::InvalidInput,"invalid endpoint"));}
        listener.set_nonblocking(true)?;
        let(security,invitation)=SecureLobby::new().map_err(|_|io::Error::other("lobby security unavailable"))?;
        let invite=Offer{endpoint:advertised,invitation}.text().ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"invalid private invitation"))?;
        let(sender,admitted)=mpsc::sync_channel(1);let(disconnect,commands)=mpsc::sync_channel(1);
        let stop=Arc::new(AtomicBool::new(false));let cancelled=stop.clone();
        thread::Builder::new().name("soulfu-coop-lobby".into()).spawn(move||{
            let mut lobby=Lobby::new(identity);
            while !cancelled.load(Ordering::Acquire){
                match commands.try_recv(){
                    Ok((peer,generation))=>{lobby.disconnect(peer,generation);},
                    Err(TryRecvError::Disconnected)=>break,Err(TryRecvError::Empty)=>{},
                }
                match listener.accept(){
                    Ok((socket,_))=>{
                        if socket.set_nonblocking(false).is_err(){continue;}
                        let _=socket.set_nodelay(true);
                        if let Ok((stream,peer,admission))=accept_guest(&security,&mut lobby,socket){
                            if cancelled.load(Ordering::Acquire){break;}
                            if sender.try_send(Admitted{stream,peer,admission}).is_err(){lobby.disconnect(peer,admission.generation);}
                        }
                        // Avoid busy accepting failed requests.
                        thread::sleep(Duration::from_millis(20));
                    },
                    Err(e) if e.kind()==io::ErrorKind::WouldBlock=>thread::sleep(Duration::from_millis(10)),
                    Err(_)=>break,
                }
            }
        })?;
        Ok(Self{invite,admitted,disconnect,stop})
    }
    // Export only on explicit request. Never include this value in diagnostics.
    pub(super) fn invitation(&self)->&str{&self.invite}
    pub(super) fn take_admitted(&self)->Option<Admitted>{self.admitted.try_recv().ok()}
    pub(super) fn disconnected(&self,peer:AuthenticatedPeer,generation:u64)->bool{self.disconnect.try_send((peer,generation)).is_ok()}
}
impl Drop for LobbyAcceptor{fn drop(&mut self){self.stop.store(true,Ordering::Release);}}
pub(super) struct PendingJoin{
    result:Receiver<io::Result<(GuestStream,Admission)>>,
    cancel:Arc<AtomicBool>,
}
impl PendingJoin{
    pub(super) fn start(text:&str,identity:BuildIdentity)->io::Result<Self>{Self::start_selected(text,identity,0)}
    pub(super) fn start_selected(text:&str,identity:BuildIdentity,class:u8)->io::Result<Self>{
        Self::start_profile(text,identity,class,None)
    }
    pub(super) fn start_profile(text:&str,identity:BuildIdentity,class:u8,profile:Option<HeroProfile>)->io::Result<Self>{
        if class>8||HeroProfile::decode(HeroProfile::encode(profile))!=Some(profile){return Err(io::Error::new(io::ErrorKind::InvalidInput,"invalid hero profile"));}
        let offer=Offer::parse(text).ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"invalid private invitation"))?;
        let(sender,result)=mpsc::sync_channel(1);
        let cancel=Arc::new(AtomicBool::new(false));let cancelled=cancel.clone();
        thread::Builder::new().name("soulfu-coop-join".into()).spawn(move||{
            let connected=(||{
                let socket=TcpStream::connect_timeout(&offer.endpoint,Duration::from_secs(4))?;
                if cancelled.load(Ordering::Acquire){return Err(io::Error::new(io::ErrorKind::Interrupted,"join cancelled"));}
                socket.set_nodelay(true)?;
                join_guest_profile(&offer.invitation,identity,class,profile,socket).map_err(|_|io::Error::new(io::ErrorKind::PermissionDenied,"invitation or game version rejected"))
            })();
            if !cancelled.load(Ordering::Acquire){let _=sender.try_send(connected);}
        })?;
        Ok(Self{result,cancel})
    }
    pub(super) fn poll(&self)->Option<io::Result<(GuestStream,Admission)>>{
        match self.result.try_recv(){Ok(r)=>Some(r),Err(TryRecvError::Empty)=>None,Err(TryRecvError::Disconnected)=>Some(Err(io::Error::other("connection closed")))}
    }
}
impl Drop for PendingJoin{fn drop(&mut self){self.cancel.store(true,Ordering::Release);}}

#[cfg(test)]
mod tests{
    use super::*;
    use std::{net::{Ipv4Addr,SocketAddrV4},time::Instant};
    #[test]
    fn invitation_text_roundtrip_and_rejects_invalid_address(){
        let(_,invitation)=SecureLobby::new().unwrap();
        let packet=Offer{endpoint:"127.0.0.1:34567".parse().unwrap(),invitation};
        let text=packet.text().unwrap();let parsed=Offer::parse(&text).unwrap();assert_eq!(parsed.text().unwrap(),text);
        assert_eq!(text.len(),78);
        assert!(is_loopback_invitation(&text));
        assert!(Offer::parse(&format!("{text} extra")).is_none());
        assert!(Offer::parse(&"x".repeat(compact_invite::MAX_CODE+1)).is_none());
        assert!(Offer::parse(&text[..text.len()-1]).is_none());
    }
    fn wait_join(join:&PendingJoin)->io::Result<(GuestStream,Admission)>{
        let until=Instant::now()+Duration::from_secs(7);
        loop{if let Some(result)=join.poll(){return result;}assert!(Instant::now()<until,"join timed out");thread::sleep(Duration::from_millis(5));}
    }
    fn wait_admission(host:&LobbyAcceptor)->Admitted{
        let until=Instant::now()+Duration::from_secs(2);
        loop{if let Some(result)=host.take_admitted(){return result;}assert!(Instant::now()<until,"host admission timed out");thread::sleep(Duration::from_millis(5));}
    }
    #[test]
    #[ignore="explicit owner permission needed; localhost only"]
    fn private_lobby_worker_invite_join_reconnect(){
        assert_eq!(std::env::var_os("SOULFU_TEST_LOCAL_COOP").as_deref(),Some(std::ffi::OsStr::new("1")));
        let listener=TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST,0)).unwrap();
        let addr=listener.local_addr().unwrap();assert!(addr.ip().is_loopback());
        let identity=BuildIdentity{executable:[1;32],archive:[2;32]};
        let host=LobbyAcceptor::start(listener,addr,identity).unwrap();
        let mut bad=identity;bad.executable[0]^=1;
        assert!(wait_join(&PendingJoin::start(host.invitation(),bad).unwrap()).is_err());
        let(client,admission)=wait_join(&PendingJoin::start(host.invitation(),identity).unwrap()).unwrap();
        let admitted=wait_admission(&host);assert_eq!(admitted.admission,admission);
        assert!(wait_join(&PendingJoin::start(host.invitation(),identity).unwrap()).is_err(),"second live friend not admitted");
        let peer=admitted.peer;drop(client);drop(admitted.stream);
        assert!(host.disconnected(peer,admission.generation));
        let(client,resumed)=wait_join(&PendingJoin::start(host.invitation(),identity).unwrap()).unwrap();
        let again=wait_admission(&host);assert_eq!(again.admission,resumed);assert_eq!(again.peer,peer);
        assert_eq!(resumed.player,admission.player);assert!(resumed.generation>admission.generation);
        drop(client);drop(again);drop(host);
        let until=Instant::now()+Duration::from_secs(2);
        while TcpStream::connect_timeout(&addr,Duration::from_millis(100)).is_ok(){assert!(Instant::now()<until,"listener did not close");thread::sleep(Duration::from_millis(20));}
        println!("Shareable invitation, nonblocking host/join, wrong build and duplicate rejected, same hero reconnect, listener closed");
    }
}