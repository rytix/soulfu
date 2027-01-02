// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Explicit, cancellable two-code P2P session. Only the QUIC connection
//! carries the existing private-lobby credential and byte stream.
use super::*;
use std::{net::ToSocketAddrs,sync::{atomic::{AtomicBool,Ordering},mpsc::{self,Receiver,SyncSender,TryRecvError}},thread,time::Instant};
const OFFER_TTL:Duration=Duration::from_secs(180);
const GUEST_TTL:Duration=Duration::from_secs(90);
const STUN_REFRESH:Duration=Duration::from_secs(8);
const STUN_SERVER:&str="stun.cloudflare.com:3478";

pub enum Event {
    Offer(String),
    Answer(String),
    InnerReady(String),
    InvalidAnswer,
    Connected,
    Ended,
    Failed,
}
pub struct Session {
    events:Receiver<Event>,
    command:SyncSender<String>,
    alive:Arc<AtomicBool>,
    cancel:Arc<AtomicBool>,
}
#[derive(Clone,Copy)]
enum Mode {Internet, #[cfg(test)] Local}
impl Mode {
    fn accepts(self,addr:SocketAddr)->bool {
        match self{
            Self::Internet=>public_candidate(addr),
            #[cfg(test)] Self::Local=>addr.ip().is_loopback()&&addr.port()!=0,
        }
    }
}
fn public_candidate(addr:SocketAddr)->bool{
    // Never allow a pasted code to target a local, multicast, or reserved
    // endpoint. This is deliberately conservative; tests use a separate mode.
    if !compact_invite::valid_address(addr)||addr.port()<1024{return false;}
    match addr.ip(){
        IpAddr::V4(a)=>{let o=a.octets();!(o[0]==0||o[0]==10||o[0]==127||o[0]>=224||
            o[0]==100&&(64..=127).contains(&o[1])||o[0]==169&&o[1]==254||
            o[0]==172&&(16..=31).contains(&o[1])||o[0]==192&&(o[1]==168||o[1]==0&&(o[2]==0||o[2]==2)||o[1]==88&&o[2]==99)||
            o[0]==198&&(o[1]==18||o[1]==19||o[1]==51&&o[2]==100)||o[0]==203&&o[1]==0&&o[2]==113)},
        IpAddr::V6(a)=>{let s=a.segments();s[0]&0xe000==0x2000&&!(s[0]==0x2001&&(s[1]<0x0200||s[1]==0x0db8))&&!(s[0]==0x3fff&&s[1]&0xf000==0)},
    }
}
fn socket_for(mode:Mode,v4:bool)->io::Result<UdpSocket>{
    match mode{
        Mode::Internet=>UdpSocket::bind(if v4{"0.0.0.0:0"}else{"[::]:0"}),
        #[cfg(test)] Mode::Local=>UdpSocket::bind(if v4{"127.0.0.1:0"}else{"[::1]:0"}),
    }
}
fn stun_endpoint(mode:Mode,v4:bool)->io::Result<Option<SocketAddr>>{
    match mode{
        Mode::Internet=>STUN_SERVER.to_socket_addrs()?.find(|x|x.is_ipv4()==v4).map(Some).ok_or_else(||io::Error::other("STUN address unavailable")),
        #[cfg(test)] Mode::Local=>Ok(None),
    }
}
fn mapping(sock:&UdpSocket,server:Option<SocketAddr>,mode:Mode)->io::Result<SocketAddr>{
    let mapped=match server{Some(a)=>p2p_stun::discover(sock,a,random::<12>()?)?,None=>sock.local_addr()?};
    if !mode.accepts(mapped){return Err(io::Error::other("no usable P2P endpoint"));}
    Ok(mapped)
}
fn send(events:&SyncSender<Event>,e:Event)->io::Result<()>{
    events.try_send(e).map_err(|_|io::Error::other("P2P menu unavailable"))
}
fn canceled(cancel:&AtomicBool)->io::Result<()>{
    if cancel.load(Ordering::Acquire){Err(io::Error::new(io::ErrorKind::Interrupted,"P2P cancelled"))}else{Ok(())}
}
async fn close_on_cancel(ep:quinn::Endpoint,cancel:Arc<AtomicBool>){
    while !cancel.load(Ordering::Acquire){tokio::time::sleep(Duration::from_millis(100)).await;}
    ep.close(0u32.into(),b"closed");
}
fn runtime()->io::Result<tokio::runtime::Runtime>{tokio::runtime::Builder::new_current_thread().enable_all().build()}

impl Session {
    fn launch(run:impl FnOnce(SyncSender<Event>,Receiver<String>,Arc<AtomicBool>)->Result<()>+Send+'static)->io::Result<Self>{
        let(events,rx)=mpsc::sync_channel(8);let(command,commands)=mpsc::sync_channel(2);
        let cancel=Arc::new(AtomicBool::new(false));let alive=Arc::new(AtomicBool::new(true));
        let c=cancel.clone();let a=alive.clone();let e=events.clone();
        thread::Builder::new().name("soulfu-p2p".into()).spawn(move||{
            let outcome=run(e,commands,c.clone());
            if !c.load(Ordering::Acquire){let _=events.try_send(if outcome.is_ok(){Event::Ended}else{Event::Failed});}
            a.store(false,Ordering::Release);
        })?;
        Ok(Self{events:rx,command,alive,cancel})
    }
    #[cfg(test)] pub fn host_local(inner_code:String)->io::Result<Self>{Self::host_mode(inner_code,Mode::Local)}
    #[cfg(test)] pub fn guest_local(code:String)->io::Result<Self>{Self::guest_mode(code,Mode::Local)}
    pub fn host(inner_code:String)->io::Result<Self>{Self::host_mode(inner_code,Mode::Internet)}
    fn host_mode(inner_code:String,mode:Mode)->io::Result<Self>{
        let(inner,credential)=compact_invite::parse(&inner_code).filter(|(addr,_)|addr.ip().is_loopback()).ok_or_else(||io::Error::other("invalid local lobby"))?;
        Self::launch(move|events,commands,cancel|{
            let sock=socket_for(mode,true)?;let stun=stun_endpoint(mode,true)?;
            let(auth,invite)=HostAuth::new()?;let mut endpoint=mapping(&sock,stun,mode)?;
            send(&events,Event::Offer(invite.text(endpoint).ok_or_else(||io::Error::other("invalid offer"))?))?;
            let deadline=Instant::now()+OFFER_TTL;let mut refresh=Instant::now()+STUN_REFRESH;
            let peer=loop{
                canceled(&cancel)?;
                if Instant::now()>=deadline{return Err(io::Error::other("offer expired").into());}
                if Instant::now()>=refresh{
                    let now=mapping(&sock,stun,mode)?;
                    if now!=endpoint{endpoint=now;send(&events,Event::Offer(invite.text(endpoint).ok_or_else(||io::Error::other("invalid offer"))?))?;}
                    refresh=Instant::now()+STUN_REFRESH;
                }
                match commands.recv_timeout(Duration::from_millis(100)){
                    Ok(answer)=>{if let Some(a)=verify_answer(&invite,&answer).filter(|a|mode.accepts(*a)&&a.is_ipv4()==endpoint.is_ipv4()){break a;}else{send(&events,Event::InvalidAnswer)?;}},
                    Err(mpsc::RecvTimeoutError::Timeout)=>{},
                    Err(mpsc::RecvTimeoutError::Disconnected)=>return Err(io::Error::new(io::ErrorKind::Interrupted,"P2P closed").into())
                }
            };
            let rt=runtime()?;rt.block_on(async move{
                let raw=sock.try_clone()?;let ep=bound_endpoint(sock,Some(auth.config.clone()))?;
                let stopper=tokio::spawn(close_on_cancel(ep.clone(),cancel.clone()));
                let puncher=tokio::spawn(async move{for _ in 0..48{let _=raw.send_to(b"SFP1",peer);tokio::time::sleep(Duration::from_millis(250)).await;}});
                let out=host_game(&ep,&auth,peer,inner,credential,&events).await;
                puncher.abort();stopper.abort();out
            })
        })
    }
    pub fn guest(code:String)->io::Result<Self>{Self::guest_mode(code,Mode::Internet)}
    fn guest_mode(code:String,mode:Mode)->io::Result<Self>{
        let(addr,invite)=Invite::parse(&code).filter(|(a,_)|mode.accepts(*a)).ok_or_else(||io::Error::other("invalid P2P offer"))?;
        Self::launch(move|events,_,cancel|{
            let sock=socket_for(mode,addr.is_ipv4())?;let stun=stun_endpoint(mode,addr.is_ipv4())?;
            let endpoint=mapping(&sock,stun,mode)?;
            let response=answer(&invite,endpoint).ok_or_else(||io::Error::other("invalid answer"))?;
            send(&events,Event::Answer(response))?;
            let rt=runtime()?;rt.block_on(async move{
                let mut ep=bound_endpoint(sock,None)?;ep.set_default_client_config(invite.client()?);
                let stopper=tokio::spawn(close_on_cancel(ep.clone(),cancel.clone()));
                let out=guest_game(&ep,&invite,addr,&events,&cancel).await;
                stopper.abort();out
            })
        })
    }
    pub fn poll(&self)->Option<Event>{
        match self.events.try_recv(){Ok(e)=>Some(e),Err(TryRecvError::Empty|TryRecvError::Disconnected)=>None}
    }
    pub fn submit_answer(&self,answer:String)->bool{
        if answer.len()>72{return false;}
        self.command.try_send(answer).is_ok()
    }
    pub fn alive(&self)->bool{self.alive.load(Ordering::Acquire)}
}
impl Drop for Session{fn drop(&mut self){self.cancel.store(true,Ordering::Release);}}

async fn host_game(ep:&quinn::Endpoint,auth:&HostAuth,expected:SocketAddr,inner:SocketAddr,credential:[u8;48],events:&SyncSender<Event>)->Result<()>{
    let deadline=tokio::time::Instant::now()+Duration::from_secs(15);
    let incoming=loop{
        let i=tokio::time::timeout_at(deadline,ep.accept()).await?.ok_or_else(||io::Error::other("no incoming connection"))?;
        if i.remote_address()==expected{break i;}
        i.ignore();
    };
    let conn=tokio::time::timeout(Duration::from_secs(5),incoming).await??;
    let(mut tx,mut rx)=tokio::time::timeout(Duration::from_secs(4),conn.accept_bi()).await??;
    let mut proof=[0;PROOF_BYTES];
    tokio::time::timeout(Duration::from_secs(4),rx.read_exact(&mut proof)).await??;
    if !auth.check(&proof){conn.close(1u32.into(),b"invite rejected");return Err(io::Error::other("invitation rejected").into());}
    // The inner address was validated to be loopback at construction.
    let tcp=tokio::time::timeout(Duration::from_secs(2),tokio::net::TcpStream::connect(inner)).await??;
    tcp.set_nodelay(true)?;
    tx.write_all(b"OK").await?;tx.write_all(&credential).await?;
    send(events,Event::Connected)?;
    bridge_quic_tcp(tcp,rx,tx).await?;
    Ok(())
}

async fn guest_game(ep:&quinn::Endpoint,invite:&Invite,addr:SocketAddr,events:&SyncSender<Event>,cancel:&AtomicBool)->Result<()>{
    // The answer is visible before connecting, so the player can send it
    // while the same UDP socket attempts NAT traversal.
    let deadline=Instant::now()+GUEST_TTL;
    let conn=loop{
        canceled(cancel)?;
        if Instant::now()>=deadline{return Err(io::Error::other("P2P connection expired").into());}
        let attempt=tokio::time::timeout(Duration::from_secs(5),ep.connect(addr,NAME)?).await;
        if let Ok(Ok(c))=attempt{break c;}
        tokio::time::sleep(Duration::from_millis(150)).await;
    };
    let(mut tx,mut rx)=conn.open_bi().await?;
    tx.write_all(&invite.proof).await?;
    let mut ack=[0;2];tokio::time::timeout(Duration::from_secs(4),rx.read_exact(&mut ack)).await??;
    if ack!=*b"OK"{return Err(io::Error::other("admission rejected").into());}
    let mut credential=[0;48];
    tokio::time::timeout(Duration::from_secs(4),rx.read_exact(&mut credential)).await??;
    let listener=tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let code=compact_invite::format(listener.local_addr()?,&credential).ok_or_else(||io::Error::other("invalid loopback invite"))?;
    send(events,Event::InnerReady(code))?;
    let(tcp,source)=tokio::time::timeout(Duration::from_secs(8),listener.accept()).await??;
    if !source.ip().is_loopback(){return Err(io::Error::other("nonlocal bridge client").into());}
    tcp.set_nodelay(true)?;
    send(events,Event::Connected)?;
    bridge_quic_tcp(tcp,rx,tx).await?;
    Ok(())
}

pub fn valid_offer(code:&str)->bool{Invite::parse(code).is_some_and(|(addr,_)|public_candidate(addr))}
pub fn valid_answer_text(code:&str)->bool{
    let Some(s)=code.trim().strip_prefix("SFA-")else{return false;};
    if s.len()>68{return false;}
    compact_invite::decode(s).is_some_and(|b|matches!((b.first(),b.len()),(Some(4),39)|(Some(6),51)))
}
#[cfg(test)]
mod tests{
    use super::*;
    use std::{io::{Read,Write},net::{TcpListener,TcpStream}};
    fn wait(s:&Session,which:u8)->String{
        let until=Instant::now()+Duration::from_secs(8);
        while Instant::now()<until{
            match s.poll(){
                Some(Event::Offer(c)) if which==1=>return c,
                Some(Event::Answer(c)) if which==2=>return c,
                Some(Event::InnerReady(c)) if which==3=>return c,
                Some(Event::Failed|Event::Ended)=>panic!("P2P session closed"),
                _=>{},
            }
            thread::sleep(Duration::from_millis(10));
        }panic!("P2P event timeout");
    }
    #[test]fn workers_transfer_inner_lobby_token_and_game_bytes(){
        let listener=TcpListener::bind("127.0.0.1:0").unwrap();
        let cred=[55;48];let inner=compact_invite::format(listener.local_addr().unwrap(),&cred).unwrap();
        let host=Session::host_mode(inner,Mode::Local).unwrap();
        let offer=wait(&host,1);let guest=Session::guest_mode(offer,Mode::Local).unwrap();
        let response=wait(&guest,2);assert!(valid_answer_text(&response));assert!(host.submit_answer("SFA-invalid".into()));assert!(host.submit_answer(response));
        let ready=wait(&guest,3);let(addr,received)=compact_invite::parse(&ready).unwrap();assert_eq!(received,cred);
        let server=thread::spawn(move||{
            let(mut s,_)=listener.accept().unwrap();s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut b=[0;11];s.read_exact(&mut b).unwrap();s.write_all(&b).unwrap();s.shutdown(std::net::Shutdown::Write).unwrap();
        });
        let mut client=TcpStream::connect_timeout(&addr,Duration::from_secs(2)).unwrap();
        client.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        client.write_all(b"game-packet").unwrap();client.shutdown(std::net::Shutdown::Write).unwrap();
        let mut out=[0;11];client.read_exact(&mut out).unwrap();assert_eq!(&out,b"game-packet");server.join().unwrap();
    }
    #[test]fn public_mode_never_targets_local_addresses(){
        for addr in ["127.0.0.1:42773","192.168.0.1:42773","100.64.0.1:42773","[::1]:42773","[fe80::1]:42773","8.8.8.8:53"]{
            assert!(!public_candidate(addr.parse().unwrap()));
        }
        assert!(public_candidate("8.8.8.8:42773".parse().unwrap()));
    }
    #[test]fn dropped_host_terminates_waiting_worker(){
        let addr="127.0.0.1:34567".parse().unwrap();let host=Session::host_mode(compact_invite::format(addr,&[9;48]).unwrap(),Mode::Local).unwrap();
        let _=wait(&host,1);let alive=host.alive.clone();drop(host);
        let deadline=Instant::now()+Duration::from_secs(2);
        while alive.load(Ordering::Acquire)&&Instant::now()<deadline{thread::sleep(Duration::from_millis(10));}
        assert!(!alive.load(Ordering::Acquire));
    }
}
