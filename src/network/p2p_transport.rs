// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.
#![forbid(unsafe_code)]
#![allow(dead_code)]
use super::compact_invite;
mod p2p_stun;
use std::{error::Error,io,net::{IpAddr,SocketAddr,UdpSocket},sync::Arc,time::Duration};
use rcgen::{CertificateParams,ExtendedKeyUsagePurpose,KeyPair,KeyUsagePurpose};
use ring::{digest,hmac,rand::{SecureRandom,SystemRandom}};
use rustls::{ClientConfig,ServerConfig,DigitallySignedStruct,SignatureScheme,Error as TlsError};
use rustls::pki_types::{CertificateDer,PrivatePkcs8KeyDer,ServerName,UnixTime};
use quinn::crypto::rustls::{QuicClientConfig,QuicServerConfig};
const NAME:&str="soulfu-private.invalid";
const ALPN:&[u8]=b"soulfu-p2p-1";
const PROOF_BYTES:usize=16;
type Result<T>=std::result::Result<T,Box<dyn Error+Send+Sync>>;
#[derive(Debug)]
struct PinnedHost{pin:[u8;32],provider:Arc<rustls::crypto::CryptoProvider>}
impl rustls::client::danger::ServerCertVerifier for PinnedHost{
    fn verify_server_cert(&self,cert:&CertificateDer<'_>,intermediates:&[CertificateDer<'_>],name:&ServerName<'_>,_ocsp:&[u8],_now:UnixTime)
        ->std::result::Result<rustls::client::danger::ServerCertVerified,TlsError>{
        let expected=ServerName::try_from(NAME).map_err(|_|TlsError::General("invalid lobby name".into()))?;
        if name!=&expected||!intermediates.is_empty()||digest::digest(&digest::SHA256,cert.as_ref()).as_ref()!=self.pin{
            return Err(TlsError::General("private host certificate mismatch".into()));
        }
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(&self,_message:&[u8],_cert:&CertificateDer<'_>,_dss:&DigitallySignedStruct)
        ->std::result::Result<rustls::client::danger::HandshakeSignatureValid,TlsError>{
        Err(TlsError::General("private lobby requires TLS 1.3".into()))
    }
    fn verify_tls13_signature(&self,message:&[u8],cert:&CertificateDer<'_>,dss:&DigitallySignedStruct)
        ->std::result::Result<rustls::client::danger::HandshakeSignatureValid,TlsError>{
        rustls::crypto::verify_tls13_signature(message,cert,dss,&self.provider.signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self)->Vec<SignatureScheme>{self.provider.signature_verification_algorithms.supported_schemes()}
}

fn random<const N:usize>()->io::Result<[u8;N]>{let mut v=[0;N];SystemRandom::new().fill(&mut v).map_err(|_|io::Error::other("secure random unavailable"))?;Ok(v)}
struct Invite{pin:[u8;32],proof:[u8;PROOF_BYTES]}
impl Invite{
    fn text(&self,addr:SocketAddr)->Option<String>{let mut bytes=[0;48];bytes[..32].copy_from_slice(&self.pin);bytes[32..].copy_from_slice(&self.proof);let c=compact_invite::format(addr,&bytes)?;Some(c.replacen("SF6-","SFP-",1))}
    fn parse(c:&str)->Option<(SocketAddr,Self)>{let c=c.trim().strip_prefix("SFP-")?;if c.len()>90{return None;}let(a,b)=compact_invite::parse(&format!("SF6-{c}"))?;Some((a,Self{pin:b[..32].try_into().ok()?,proof:b[32..].try_into().ok()?}))}
    fn client(&self)->Result<quinn::ClientConfig>{
        let provider=Arc::new(rustls::crypto::ring::default_provider());
        let mut config=ClientConfig::builder_with_provider(provider.clone()).with_protocol_versions(&[&rustls::version::TLS13])?.dangerous()
            .with_custom_certificate_verifier(Arc::new(PinnedHost{pin:self.pin,provider})).with_no_client_auth();
        config.alpn_protocols=vec![ALPN.to_vec()];
        config.resumption=rustls::client::Resumption::disabled();
        let mut c=quinn::ClientConfig::new(Arc::new(QuicClientConfig::try_from(config)?));
        c.transport_config(transport());Ok(c)
    }
}
// Capped stream count and idle duration; no unsecured datagrams for game data.
fn transport()->Arc<quinn::TransportConfig>{
    let mut t=quinn::TransportConfig::default();
    t.max_concurrent_bidi_streams(1u32.into());
    t.max_concurrent_uni_streams(0u32.into());
    t.max_idle_timeout(Some(Duration::from_secs(15).try_into().unwrap()));
    t.keep_alive_interval(Some(Duration::from_secs(4)));
    Arc::new(t)
}
struct HostAuth{config:quinn::ServerConfig,key:hmac::Key,tag:hmac::Tag}
impl HostAuth{
    fn new()->Result<(Self,Invite)>{
        let mut params=CertificateParams::new(vec![NAME.into()])?;
        params.key_usages=vec![KeyUsagePurpose::DigitalSignature];
        params.extended_key_usages=vec![ExtendedKeyUsagePurpose::ServerAuth];
        let key=KeyPair::generate()?;let cert=params.self_signed(&key)?;
        let mut pin=[0;32];pin.copy_from_slice(digest::digest(&digest::SHA256,cert.der().as_ref()).as_ref());
        let provider=Arc::new(rustls::crypto::ring::default_provider());
        let mut cfg=ServerConfig::builder_with_provider(provider).with_protocol_versions(&[&rustls::version::TLS13])?.with_no_client_auth()
            .with_single_cert(vec![cert.der().clone()],PrivatePkcs8KeyDer::from(key.serialize_der()).into())?;
        cfg.alpn_protocols=vec![ALPN.to_vec()];cfg.send_tls13_tickets=0;
        let mut config=quinn::ServerConfig::with_crypto(Arc::new(QuicServerConfig::try_from(cfg)?));
        config.transport_config(transport());
        let proof=random::<PROOF_BYTES>()?;
        let key=hmac::Key::new(hmac::HMAC_SHA256,&random::<32>()?);
        let tag=hmac::sign(&key,&proof);
        Ok((Self{config,key,tag},Invite{pin,proof}))
    }
    fn check(&self,proof:&[u8;PROOF_BYTES])->bool{hmac::verify(&self.key,proof,self.tag.as_ref()).is_ok()}
}
fn endpoint_bytes(addr:SocketAddr)->Option<Vec<u8>>{
    if !compact_invite::valid_address(addr){return None;}
    let mut b=Vec::new();
    match addr.ip(){IpAddr::V4(v)=>{b.push(4);b.extend(v.octets())},IpAddr::V6(v)=>{b.push(6);b.extend(v.octets())}};
    b.extend(addr.port().to_be_bytes());Some(b)
}
fn answer(invite:&Invite,addr:SocketAddr)->Option<String>{
    let mut b=endpoint_bytes(addr)?;
    let key=hmac::Key::new(hmac::HMAC_SHA256,&invite.proof);
    let mut ctx=hmac::Context::with_key(&key);ctx.update(b"SFP1-answer");ctx.update(&invite.pin);ctx.update(&b);
    b.extend(ctx.sign().as_ref());Some(format!("SFA-{}",compact_invite::encode(&b)))
}
fn verify_answer(invite:&Invite,text:&str)->Option<SocketAddr>{
    let s=text.trim().strip_prefix("SFA-")?;if s.len()>68{return None;}
    let b=compact_invite::decode(s)?;
    let (addr,n)=match(b.first()?,b.len()){
        (4,39)=>(SocketAddr::new(IpAddr::from(<[u8;4]>::try_from(&b[1..5]).ok()?),u16::from_be_bytes(b[5..7].try_into().ok()?)),7),
        (6,51)=>(SocketAddr::new(IpAddr::from(<[u8;16]>::try_from(&b[1..17]).ok()?),u16::from_be_bytes(b[17..19].try_into().ok()?)),19),
        _=>return None,
    };
    if !compact_invite::valid_address(addr){return None;}
    let key=hmac::Key::new(hmac::HMAC_SHA256,&invite.proof);
    let mut m=b"SFP1-answer".to_vec();m.extend(invite.pin);m.extend(&b[..n]);
    hmac::verify(&key,&m,&b[n..]).ok()?;Some(addr)
}
fn bound_endpoint(sock:UdpSocket,server:Option<quinn::ServerConfig>)->io::Result<quinn::Endpoint>{
    quinn::Endpoint::new(quinn::EndpointConfig::default(),server,sock,Arc::new(quinn::TokioRuntime))
}
// The host opens an outbound mapping only to the manually authenticated
// answer address. No socket is exposed by default and the raw probe is not
// a game packet, never includes the invitation or responds to other sources.
async fn punch(sock:UdpSocket,addr:SocketAddr){
    for _ in 0..20 { let _=sock.send_to(b"SFP1",addr);tokio::time::sleep(Duration::from_millis(250)).await; }
}
async fn host_once(ep:&quinn::Endpoint,auth:&HostAuth,expected:SocketAddr)->Result<()> {
    let incoming=tokio::time::timeout(Duration::from_secs(7),ep.accept()).await?.ok_or_else(||io::Error::other("no incoming connection"))?;
    if incoming.remote_address()!=expected {return Err(io::Error::other("uninvited endpoint").into());}
    let conn=incoming.await?;
    let (mut tx,mut rx)=tokio::time::timeout(Duration::from_secs(4),conn.accept_bi()).await??;
    let mut proof=[0;PROOF_BYTES];
    tokio::time::timeout(Duration::from_secs(4),rx.read_exact(&mut proof)).await??;
    if !auth.check(&proof){conn.close(1u32.into(),b"invite rejected");return Err(io::Error::other("invitation rejected").into());}
    tx.write_all(b"OK").await?;
    // A bounded, known test payload verifies encrypted two-way delivery.
    let mut payload=[0;5];tokio::time::timeout(Duration::from_secs(4),rx.read_exact(&mut payload)).await??;
    tx.write_all(&payload).await?;tx.finish()?; let _=tokio::time::timeout(Duration::from_secs(3),tx.stopped()).await;
    Ok(())
}
async fn guest_once(ep:&quinn::Endpoint,invite:&Invite,addr:SocketAddr)->Result<()> {
    let conn=tokio::time::timeout(Duration::from_secs(7),ep.connect(addr,NAME)?).await??;
    let (mut tx,mut rx)=conn.open_bi().await?;
    tx.write_all(&invite.proof).await?;
    let mut ack=[0;2];tokio::time::timeout(Duration::from_secs(4),rx.read_exact(&mut ack)).await??;
    if ack!=*b"OK"{return Err(io::Error::other("admission rejected").into());}
    tx.write_all(b"hello").await?;tx.finish()?;
    let mut bytes=[0;5];tokio::time::timeout(Duration::from_secs(4),rx.read_exact(&mut bytes)).await??;
    if bytes!=*b"hello"{return Err(io::Error::other("delivery mismatch").into());}
    Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    fn runtime()->tokio::runtime::Runtime{tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap()}
    #[test]fn answer_is_short_and_authenticated(){
        let(_,i)=HostAuth::new().unwrap();
        for a in ["192.0.2.1:42773","[2001:db8::1]:42773"]{
            let a=a.parse().unwrap();let c=answer(&i,a).unwrap();assert_eq!(verify_answer(&i,&c),Some(a));
            let(_,other)=HostAuth::new().unwrap();assert!(verify_answer(&other,&c).is_none());
            let o=i.text(a).unwrap();assert_eq!(Invite::parse(&o).unwrap().0,a);assert_eq!(o.len(),if a.is_ipv4(){78}else{94});
            assert_eq!(c.len(),if a.is_ipv4(){56}else{72});
        }
    }
    async fn pair(bad_pin:bool,bad_proof:bool)->(bool,bool){
        let(host_auth,invite)=HostAuth::new().unwrap();
        let hs=UdpSocket::bind("127.0.0.1:0").unwrap();let ha=hs.local_addr().unwrap();
        let gs=UdpSocket::bind("127.0.0.1:0").unwrap();let ga=gs.local_addr().unwrap();
        let (_,mut incoming)=Invite::parse(&invite.text(ha).unwrap()).unwrap();
        let reply=answer(&incoming,ga).unwrap();let expected=verify_answer(&invite,&reply).unwrap();
        if bad_pin{incoming.pin[0]^=1;}if bad_proof{incoming.proof[0]^=1;}
        let raw=hs.try_clone().unwrap();
        let h=bound_endpoint(hs,Some(host_auth.config.clone())).unwrap();
        let mut g=bound_endpoint(gs,None).unwrap();g.set_default_client_config(incoming.client().unwrap());
        let p=tokio::spawn(punch(raw,expected));
        let host=tokio::spawn(async move {host_once(&h,&host_auth,expected).await.is_ok()});
        let guest=guest_once(&g,&incoming,ha).await.is_ok();
        let h=host.await.unwrap();p.abort();(h,guest)
    }
    #[test]fn pinned_quic_and_bearer_proof(){runtime().block_on(async{assert_eq!(pair(false,false).await,(true,true));});}
    #[test]fn rejects_wrong_pin_and_proof(){runtime().block_on(async{assert_eq!(pair(true,false).await,(false,false));assert_eq!(pair(false,true).await,(false,false));});}
}

// QUIC can carry the unchanged SoulFu stream protocol through local sockets.
// TCP ends at each local bridge: game traffic crossing the Internet is QUIC.
// The inner existing lobby still authenticates its own token/version.
// No bridge targets any address except an explicitly supplied loopback port.
async fn bridge_quic_tcp(tcp: tokio::net::TcpStream, rx: quinn::RecvStream, tx: quinn::SendStream)->io::Result<(u64,u64)>{
    let mut tcp=tcp;
    let mut quic=tokio::io::join(rx,tx);
    let counts=tokio::io::copy_bidirectional(&mut tcp,&mut quic).await?;
    let (_,tx)=quic.into_inner();
    match tokio::time::timeout(Duration::from_secs(5),tx.stopped()).await {
        Ok(Ok(None))=>Ok(counts),
        _=>Err(io::Error::other("QUIC stream termination was not acknowledged")),
    }
}
async fn host_tunnel(ep:&quinn::Endpoint,auth:&HostAuth,expected:SocketAddr,local:SocketAddr)->Result<(u64,u64)> {
    if !local.ip().is_loopback(){return Err(io::Error::other("inner endpoint must be loopback").into());}
    let incoming=tokio::time::timeout(Duration::from_secs(12),ep.accept()).await?.ok_or_else(||io::Error::other("no incoming connection"))?;
    if incoming.remote_address()!=expected{return Err(io::Error::other("uninvited endpoint").into());}
    let conn=tokio::time::timeout(Duration::from_secs(5),incoming).await??;
    let (mut tx,mut rx)=tokio::time::timeout(Duration::from_secs(4),conn.accept_bi()).await??;
    let mut proof=[0;PROOF_BYTES];
    tokio::time::timeout(Duration::from_secs(4),rx.read_exact(&mut proof)).await??;
    if !auth.check(&proof){conn.close(1u32.into(),b"invite rejected");return Err(io::Error::other("invitation rejected").into());}
    let tcp=tokio::time::timeout(Duration::from_secs(2),tokio::net::TcpStream::connect(local)).await??;
    tx.write_all(b"OK").await?;
    let copied=bridge_quic_tcp(tcp,rx,tx).await?;
    // Let the peer observe stream end before dropping the endpoint/connection.
    Ok(copied)
}
async fn guest_tunnel(ep:&quinn::Endpoint,invite:&Invite,addr:SocketAddr,listener:tokio::net::TcpListener)->Result<(u64,u64)>{
    if !listener.local_addr()?.ip().is_loopback(){return Err(io::Error::other("local listener must be loopback").into());}
    let conn=tokio::time::timeout(Duration::from_secs(12),ep.connect(addr,NAME)?).await??;
    let (mut tx,mut rx)=conn.open_bi().await?;
    tx.write_all(&invite.proof).await?;
    let mut ack=[0;2];tokio::time::timeout(Duration::from_secs(4),rx.read_exact(&mut ack)).await??;
    if ack!=*b"OK"{return Err(io::Error::other("admission rejected").into());}
    let(tcp,source)=tokio::time::timeout(Duration::from_secs(8),listener.accept()).await??;
    if !source.ip().is_loopback(){return Err(io::Error::other("nonlocal bridge client").into());}
    let copied=bridge_quic_tcp(tcp,rx,tx).await?;
    Ok(copied)
}

#[cfg(test)]
mod bridge_tests{
    use super::*;
    use tokio::io::{AsyncReadExt,AsyncWriteExt};
    #[test]
    fn local_tcp_bridge_preserves_binary_stream_and_half_close(){
        let rt=tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async{
            let(auth,invite)=HostAuth::new().unwrap();
            let hs=UdpSocket::bind("127.0.0.1:0").unwrap();let ha=hs.local_addr().unwrap();
            let gs=UdpSocket::bind("127.0.0.1:0").unwrap();let ga=gs.local_addr().unwrap();
            let host_listener=tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();let host_local=host_listener.local_addr().unwrap();
            let guest_listener=tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();let guest_local=guest_listener.local_addr().unwrap();
            let h=bound_endpoint(hs,Some(auth.config.clone())).unwrap();
            let mut g=bound_endpoint(gs,None).unwrap();g.set_default_client_config(invite.client().unwrap());
            let hm=tokio::spawn(async move{host_tunnel(&h,&auth,ga,host_local).await.unwrap()});
            let gm=tokio::spawn(async move{guest_tunnel(&g,&invite,ha,guest_listener).await.unwrap()});
            let count=131072;
            let expected:Vec<u8>=(0..count).map(|i|(i%251)as u8).collect();
            let server_expected=expected.clone();
            let server=tokio::spawn(async move{
                let(mut s,_)=host_listener.accept().await.unwrap();
                let mut req=Vec::new();s.read_to_end(&mut req).await.unwrap();
                assert!(req==server_expected,"binary input mismatch: {} of {} bytes",req.len(),server_expected.len());
                s.write_all(&req).await.unwrap();s.shutdown().await.unwrap();
            });
            let mut c=tokio::net::TcpStream::connect(guest_local).await.unwrap();
            c.write_all(&expected).await.unwrap();c.shutdown().await.unwrap();
            let mut result=Vec::new();
            tokio::time::timeout(Duration::from_secs(10),c.read_to_end(&mut result)).await.unwrap().unwrap();
            assert!(result==expected,"binary echo mismatch: received {} of {} bytes",result.len(),expected.len());
            server.await.unwrap();
            let h=tokio::time::timeout(Duration::from_secs(5),hm).await.unwrap().unwrap();
            let g=tokio::time::timeout(Duration::from_secs(5),gm).await.unwrap().unwrap();
            assert_eq!(h,(count as u64,count as u64));assert_eq!(g,h);
        });
    }
}


mod p2p_session;
pub(super) use p2p_session::{Session,Event,valid_offer,valid_answer_text};
#[cfg(test)]
mod real_lobby_p2p_test {
    use super::super::{lobby_worker::{LobbyAcceptor,PendingJoin},private_lobby::{BuildIdentity,HeroProfile}};
    use super::p2p_session::{Session,Event};
    use std::{net::TcpListener,io::{Read,Write},thread,time::{Duration,Instant}};
    fn code(s:&Session,w:u8)->String{
        let until=Instant::now()+Duration::from_secs(8);
        while Instant::now()<until{
            match s.poll(){
                Some(Event::Offer(c)) if w==1=>return c,
                Some(Event::Answer(c)) if w==2=>return c,
                Some(Event::InnerReady(c)) if w==3=>return c,
                Some(Event::Failed|Event::Ended)=>panic!("P2P closed before code"),
                _=>{},
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("P2P code timeout")
    }
    #[test]
    fn actual_soulfu_private_lobby_accepts_profile_over_quic_bridge(){
        let identity=BuildIdentity{executable:[17;32],archive:[21;32]};
        let listener=TcpListener::bind("127.0.0.1:0").unwrap();
        let addr=listener.local_addr().unwrap();
        let lobby=LobbyAcceptor::start(listener,addr,identity).unwrap();
        let p2p_host=Session::host_local(lobby.invitation().to_owned()).unwrap();
        let invite=code(&p2p_host,1);
        let p2p_guest=Session::guest_local(invite).unwrap();
        let answer=code(&p2p_guest,2);
        assert!(p2p_host.submit_answer(answer));
        let inner=code(&p2p_guest,3);
        let profile=HeroProfile::new(33,[4,5],b"Kenzo").unwrap();
        let join=PendingJoin::start_profile(&inner,identity,5,Some(profile)).unwrap();
        let until=Instant::now()+Duration::from_secs(8);
        let(mut stream,admission)=loop{
            if let Some(r)=join.poll(){break r.unwrap();}
            assert!(Instant::now()<until,"inner handshake timeout");thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(admission.class,5);assert_eq!(admission.profile,Some(profile));assert_eq!(admission.player,1);
        let mut accepted=loop{
            if let Some(a)=lobby.take_admitted(){break a;}
            assert!(Instant::now()<until,"inner lobby did not admit");thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(accepted.admission,admission);
        stream.write_all(b"intent").unwrap();stream.flush().unwrap();
        let mut buf=[0;6];accepted.stream.read_exact(&mut buf).unwrap();assert_eq!(&buf,b"intent");
        accepted.stream.write_all(b"world").unwrap();accepted.stream.flush().unwrap();
        let mut result=[0;5];stream.read_exact(&mut result).unwrap();assert_eq!(&result,b"world");
    }
}
