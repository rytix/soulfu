// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! TLS 1.3 for the private lobby. Every host generates a fresh certificate.
//! The invitation pins its exact SHA-256 fingerprint and carries a random
//! 128-bit bearer token. TLS still proves possession of the certificate key.
//! Only the authenticated stream may deliver game messages.
#![allow(dead_code)]
use std::{error::Error,io::{self,Read,Write},net::TcpStream,sync::Arc};
use rcgen::{CertificateParams,ExtendedKeyUsagePurpose,KeyPair,KeyUsagePurpose};
use ring::{digest,hmac,rand::{SecureRandom,SystemRandom}};
use rustls::{ClientConfig,ClientConnection,ServerConfig,ServerConnection,StreamOwned,DigitallySignedStruct,SignatureScheme,Error as TlsError};
use rustls::pki_types::{CertificateDer,PrivatePkcs8KeyDer,ServerName,UnixTime};
use super::private_lobby::{AuthenticatedPeer,BuildIdentity,Hello,Lobby,Admission,HELLO_LEN,HeroProfile,PROFILE_BYTES};
const NAME:&str="soulfu-private.invalid";
const ALPN:&[u8]=b"soulfu-coop-6";
const PROOF_BYTES:usize=16;

type Result<T>=std::result::Result<T,Box<dyn Error+Send+Sync>>;

// The public pin authenticates exactly this ephemeral host certificate, not
// a hostname supplied by the internet peer. Rustls verifies CertificateVerify
// with its normal provider algorithms; a match alone is never a handshake.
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
/// Treat this invitation as a password: never log or expose it publicly.
pub(super) struct Invitation{pin:[u8;32],proof:[u8;PROOF_BYTES]}
impl Invitation{
    pub(super) fn encode(&self)->[u8;48]{
        let mut bytes=[0;48];bytes[..32].copy_from_slice(&self.pin);bytes[32..].copy_from_slice(&self.proof);bytes
    }
    pub(super) fn decode(b:&[u8])->Option<Self>{
        if b.len()!=48{return None;}
        Some(Self{pin:b[..32].try_into().ok()?,proof:b[32..].try_into().ok()?})
    }
    fn client(&self)->Result<ClientConnection>{
        let provider=Arc::new(rustls::crypto::ring::default_provider());
        let mut config=ClientConfig::builder_with_provider(provider.clone())
            .with_protocol_versions(&[&rustls::version::TLS13])?
            .dangerous().with_custom_certificate_verifier(Arc::new(PinnedHost{pin:self.pin,provider}))
            .with_no_client_auth();
        config.alpn_protocols=vec![ALPN.to_vec()];
        config.resumption=rustls::client::Resumption::disabled();
        Ok(ClientConnection::new(Arc::new(config),ServerName::try_from(NAME)?.to_owned())?)
    }
}
pub(super) struct SecureLobby{config:Arc<ServerConfig>,proof_key:hmac::Key,expected_tag:hmac::Tag}
impl SecureLobby{
    pub(super) fn new()->Result<(Self,Invitation)>{
        let mut leaf_params=CertificateParams::new(vec![NAME.into()])?;
        leaf_params.key_usages=vec![KeyUsagePurpose::DigitalSignature];
        leaf_params.extended_key_usages=vec![ExtendedKeyUsagePurpose::ServerAuth];
        let key=KeyPair::generate()?;
        let leaf=leaf_params.self_signed(&key)?;
        let mut pin=[0;32];pin.copy_from_slice(digest::digest(&digest::SHA256,leaf.der().as_ref()).as_ref());
        let provider=Arc::new(rustls::crypto::ring::default_provider());
        let mut config=ServerConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&rustls::version::TLS13])?
            .with_no_client_auth()
            .with_single_cert(vec![leaf.der().clone()],PrivatePkcs8KeyDer::from(key.serialize_der()).into())?;
        config.alpn_protocols=vec![ALPN.to_vec()];config.send_tls13_tickets=0;
        // 128 random bits in the invite; compare keyed authentication tags
        // with Ring rather than comparing the bearer token directly.
        let rng=SystemRandom::new();let mut proof=[0;PROOF_BYTES];
        rng.fill(&mut proof).map_err(|_|io::Error::other("secure random unavailable"))?;
        let proof_key=hmac::Key::generate(hmac::HMAC_SHA256,&rng).map_err(|_|io::Error::other("secure random unavailable"))?;
        let expected_tag=hmac::sign(&proof_key,&proof);
        Ok((Self{config:Arc::new(config),proof_key,expected_tag},Invitation{pin,proof}))
    }
    fn server(&self)->Result<ServerConnection>{Ok(ServerConnection::new(self.config.clone())?)}

    /// Called after the server's verified TLS handshake, not on raw TCP.
    fn authenticate(&self,conn:&mut ServerConnection)->Result<AuthenticatedPeer>{
        if conn.is_handshaking()||conn.alpn_protocol()!=Some(ALPN)||conn.protocol_version()!=Some(rustls::ProtocolVersion::TLSv1_3){
            return Err(io::Error::new(io::ErrorKind::PermissionDenied,"secure handshake required").into());
        }
        let mut proof=[0u8;PROOF_BYTES];
        conn.reader().read_exact(&mut proof)?;
        self.verify_proof(conn,&proof)
    }
    fn verify_proof(&self,conn:&ServerConnection,proof:&[u8;PROOF_BYTES])->Result<AuthenticatedPeer>{
        if conn.is_handshaking()||conn.alpn_protocol()!=Some(ALPN)||conn.protocol_version()!=Some(rustls::ProtocolVersion::TLSv1_3){
            return Err(io::Error::new(io::ErrorKind::PermissionDenied,"secure handshake required").into());
        }
        hmac::verify(&self.proof_key,proof,self.expected_tag.as_ref())
            .map_err(|_|io::Error::new(io::ErrorKind::PermissionDenied,"invitation rejected"))?;
        let mut identity=[0u8;32];identity.copy_from_slice(digest::digest(&digest::SHA256,proof).as_ref());
        Ok(AuthenticatedPeer::from_verified_invitation(identity))
    }
}
// A deadline applies to the entire handshake or frame, not to each byte.
pub(super) struct TimedSocket{socket:TcpStream,deadline:std::time::Instant}
impl TimedSocket{
    fn new(socket:TcpStream)->Self{Self{socket,deadline:std::time::Instant::now()+std::time::Duration::from_secs(5)}}
    pub(super) fn reset_deadline(&mut self){self.deadline=std::time::Instant::now()+std::time::Duration::from_secs(3);}
    pub(super) fn shutdown_handle(&self)->io::Result<TcpStream>{self.socket.try_clone()}
    fn remaining(&self)->io::Result<std::time::Duration>{
        let left=self.deadline.saturating_duration_since(std::time::Instant::now());
        if left.is_zero(){return Err(io::Error::new(io::ErrorKind::TimedOut,"cooperative frame deadline"));}
        Ok(left)
    }
}
impl Read for TimedSocket{
    fn read(&mut self,b:&mut [u8])->io::Result<usize>{self.socket.set_read_timeout(Some(self.remaining()?))?;self.socket.read(b)}
}
impl Write for TimedSocket{
    fn write(&mut self,b:&[u8])->io::Result<usize>{self.socket.set_write_timeout(Some(self.remaining()?))?;self.socket.write(b)}
    fn flush(&mut self)->io::Result<()>{self.socket.flush()}
}
// Admission is exchanged inside TLS, with no cleartext invitation or version.
// The caller owns the socket and sets its timeouts; these functions never bind.
pub(super) type HostStream=StreamOwned<ServerConnection,TimedSocket>;
pub(super) type GuestStream=StreamOwned<ClientConnection,TimedSocket>;
const ADMISSION_LEN:usize=14+PROFILE_BYTES;
pub(super) fn accept_guest(security:&SecureLobby,lobby:&mut Lobby,socket:TcpStream)->Result<(HostStream,AuthenticatedPeer,Admission)>{
    let mut stream=StreamOwned::new(security.server()?,TimedSocket::new(socket));
    while stream.conn.is_handshaking(){stream.conn.complete_io(&mut stream.sock)?;}
    let mut proof=[0;PROOF_BYTES];stream.read_exact(&mut proof)?;
    let peer=security.verify_proof(&stream.conn,&proof)?;
    let mut offer=[0;HELLO_LEN];stream.read_exact(&mut offer)?;
    let hello=Hello::decode(&offer).ok_or_else(||io::Error::new(io::ErrorKind::InvalidData,"invalid lobby offer"))?;
    let admission=lobby.admit(peer,hello).map_err(|_|io::Error::new(io::ErrorKind::PermissionDenied,"lobby admission denied"))?;
    let mut reply=[0;ADMISSION_LEN];
    reply[..4].copy_from_slice(b"SFA2");reply[4]=admission.player as u8;
    reply[5]=admission.class;reply[6..14].copy_from_slice(&admission.generation.to_le_bytes());reply[14..].copy_from_slice(&HeroProfile::encode(admission.profile));
    if let Err(e)=stream.write_all(&reply).and_then(|_|stream.flush()){
        lobby.disconnect(peer,admission.generation);return Err(e.into());
    }
    Ok((stream,peer,admission))
}
pub(super) fn join_guest(invitation:&Invitation,identity:BuildIdentity,socket:TcpStream)->Result<(GuestStream,Admission)>{join_guest_selected(invitation,identity,0,socket)}
pub(super) fn join_guest_selected(invitation:&Invitation,identity:BuildIdentity,class:u8,socket:TcpStream)->Result<(GuestStream,Admission)>{
    join_guest_profile(invitation,identity,class,None,socket)
}
pub(super) fn join_guest_profile(invitation:&Invitation,identity:BuildIdentity,class:u8,profile:Option<HeroProfile>,socket:TcpStream)->Result<(GuestStream,Admission)>{
    let hello=Hello::custom(identity,class,profile).ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"invalid hero profile"))?;
    let mut stream=StreamOwned::new(invitation.client()?,TimedSocket::new(socket));
    while stream.conn.is_handshaking(){stream.conn.complete_io(&mut stream.sock)?;}
    if stream.conn.alpn_protocol()!=Some(ALPN)||stream.conn.protocol_version()!=Some(rustls::ProtocolVersion::TLSv1_3){
        return Err(io::Error::new(io::ErrorKind::PermissionDenied,"secure handshake required").into());
    }
    stream.write_all(&invitation.proof)?;stream.write_all(&hello.encode())?;stream.flush()?;
    let mut reply=[0;ADMISSION_LEN];stream.read_exact(&mut reply)?;
    if reply[..4]!=*b"SFA2"||reply[4]!=1||reply[5]>8{return Err(io::Error::new(io::ErrorKind::InvalidData,"invalid admission").into());}
    let generation=u64::from_le_bytes(reply[6..14].try_into()?);let profile=HeroProfile::decode(reply[14..].try_into()?).ok_or_else(||io::Error::new(io::ErrorKind::InvalidData,"invalid hero profile"))?;
    if generation==0{return Err(io::Error::new(io::ErrorKind::InvalidData,"invalid generation").into());}
    Ok((stream,Admission{player:usize::from(reply[4]),generation,class:reply[5],profile}))
}
fn hash_file(path:&std::path::Path)->io::Result<[u8;32]>{
    let mut f=std::fs::File::open(path)?;let mut context=digest::Context::new(&digest::SHA256);
    let mut b=[0u8;65536];loop{let n=f.read(&mut b)?;if n==0{break;}context.update(&b[..n]);}
    let mut out=[0u8;32];out.copy_from_slice(context.finish().as_ref());Ok(out)
}
pub(super) fn build_identity(executable:&std::path::Path,archive:&std::path::Path)->io::Result<BuildIdentity>{
    Ok(BuildIdentity{executable:hash_file(executable)?,archive:hash_file(archive)?})
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor,Write};
    // TLS records are exchanged in memory: standard rustls handshake and
    // encryption, no fake crypto, listener or external network.
    fn handshake(c:&mut ClientConnection,s:&mut ServerConnection)->Result<()>{
        for _ in 0..16{
            let mut b=Vec::new();while c.wants_write(){c.write_tls(&mut b)?;}
            if !b.is_empty(){s.read_tls(&mut Cursor::new(b))?;s.process_new_packets()?;}
            let mut b=Vec::new();while s.wants_write(){s.write_tls(&mut b)?;}
            if !b.is_empty(){c.read_tls(&mut Cursor::new(b))?;c.process_new_packets()?;}
            if !c.is_handshaking()&&!s.is_handshaking(){return Ok(());}
        }
        Err(io::Error::other("TLS handshake did not complete").into())
    }
    fn send_proof(client:&mut ClientConnection,server:&mut ServerConnection,proof:&[u8;PROOF_BYTES])->Result<Vec<u8>>{
        client.writer().write_all(proof)?;
        let mut encrypted=Vec::new();while client.wants_write(){client.write_tls(&mut encrypted)?;}
        server.read_tls(&mut Cursor::new(&encrypted))?;server.process_new_packets()?;
        Ok(encrypted)
    }
    #[test]
    fn tls_private_invite_authenticated_and_wrong_credentials_denied(){
        let(host,invite)=SecureLobby::new().unwrap();
        let bytes=invite.encode();
        for n in 0..bytes.len(){assert!(Invitation::decode(&bytes[..n]).is_none());}
        let decoded=Invitation::decode(&bytes).unwrap();
        let mut c=decoded.client().unwrap();let mut s=host.server().unwrap();
        assert!(host.authenticate(&mut s).is_err());
        handshake(&mut c,&mut s).unwrap();
        assert_eq!(c.protocol_version(),Some(rustls::ProtocolVersion::TLSv1_3));
        let wire=send_proof(&mut c,&mut s,&decoded.proof).unwrap();
        assert!(!wire.windows(PROOF_BYTES).any(|p|p==decoded.proof),"invitation must never appear in plaintext");
        let peer=host.authenticate(&mut s).unwrap();
        let mut wrong=decoded.proof;wrong[0]^=1;
        let mut c2=decoded.client().unwrap();let mut s2=host.server().unwrap();
        handshake(&mut c2,&mut s2).unwrap();send_proof(&mut c2,&mut s2,&wrong).unwrap();
        assert!(host.authenticate(&mut s2).is_err());
        let(_,other)=SecureLobby::new().unwrap();
        let mut c3=other.client().unwrap();let mut s3=host.server().unwrap();
        assert!(handshake(&mut c3,&mut s3).is_err(),"wrong certificate fingerprint must not authenticate host");
        let mut c4=decoded.client().unwrap();let mut s4=host.server().unwrap();
        handshake(&mut c4,&mut s4).unwrap();send_proof(&mut c4,&mut s4,&decoded.proof).unwrap();
        assert_eq!(host.authenticate(&mut s4).unwrap(),peer);
    }
}