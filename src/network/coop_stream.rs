// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Length-bounded cooperative stream framing, compatible with an authenticated
//! secure stream. Neither a TCP listener nor a public connection is enabled.
//! The ignored loopback proof is explicitly authorized and binds 127.0.0.1 only.
use std::io::{self,Read,Write};
use super::{native_intent::BYTES,world_frame_r8::MAX_BYTES};
const MANIFEST:usize=super::world_frame_r8::MANIFEST_BYTES;
const HEADER:usize=9;
#[derive(Debug,PartialEq,Eq)]
pub(super) enum Message {Intent([u8;BYTES]),World{manifest:Vec<u8>,frame:Vec<u8>},Poll,Idle}
fn header(kind:u8,len:usize)->[u8;HEADER]{
    let mut b=[0;HEADER];b[..4].copy_from_slice(b"SFT1");b[4]=kind;b[5..].copy_from_slice(&(len as u32).to_le_bytes());b
}
fn invalid()->io::Error{io::Error::new(io::ErrorKind::InvalidData,"invalid cooperative stream frame")}
#[allow(dead_code)]
pub(super) fn send_intent(w:&mut impl Write,intent:&[u8;BYTES])->io::Result<()>{
    let mut packet=[0;HEADER+BYTES];
    packet[..HEADER].copy_from_slice(&header(1,BYTES));packet[HEADER..].copy_from_slice(intent);
    w.write_all(&packet)?;w.flush()
}
#[allow(dead_code)]
pub(super) fn send_world(w:&mut impl Write,manifest:&[u8],frame:&[u8])->io::Result<()>{
    if manifest.len()!=MANIFEST||frame.len()<26||frame.len()>MAX_BYTES{return Err(invalid());}
    // One contiguous application write avoids separate tiny TLS records.
    let mut packet=Vec::with_capacity(HEADER+MANIFEST+frame.len());
    packet.extend_from_slice(&header(2,MANIFEST+frame.len()));
    packet.extend_from_slice(manifest);packet.extend_from_slice(frame);
    w.write_all(&packet)?;w.flush()
}
#[allow(dead_code)]
pub(super) fn receive(r:&mut impl Read)->io::Result<Message>{
    let mut b=[0;HEADER];r.read_exact(&mut b)?;
    if b[..4]!=*b"SFT1"{return Err(invalid());}
    let len=u32::from_le_bytes(b[5..].try_into().map_err(|_|invalid())?)as usize;
    match b[4]{
        1 if len==BYTES=>{let mut p=[0;BYTES];r.read_exact(&mut p)?;Ok(Message::Intent(p))}
        2 if (MANIFEST+26..=MANIFEST+MAX_BYTES).contains(&len)=>{
            let mut manifest=vec![0;MANIFEST];r.read_exact(&mut manifest)?;
            let mut frame=vec![0;len-MANIFEST];r.read_exact(&mut frame)?;
            Ok(Message::World{manifest,frame})
        }
        3 if len==0=>Ok(Message::Poll),
        4 if len==0=>Ok(Message::Idle),
        _=>Err(invalid()),
    }
}

pub(super) fn send_poll(w:&mut impl Write)->io::Result<()>{w.write_all(&header(3,0))?;w.flush()}
pub(super) fn send_idle(w:&mut impl Write)->io::Result<()>{w.write_all(&header(4,0))?;w.flush()}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::prelude::*;
    use crate::world::test_room::TestRoom;
    #[test]
    fn coop_packets_use_one_application_write_without_changing_wire_bytes(){
        #[derive(Default)]
        struct CountWrites{writes:usize,bytes:Vec<u8>}
        impl Write for CountWrites{
            fn write(&mut self,b:&[u8])->io::Result<usize>{self.writes+=1;self.bytes.extend_from_slice(b);Ok(b.len())}
            fn flush(&mut self)->io::Result<()>{Ok(())}
        }
        let mut w=CountWrites::default();
        let input=[10;BYTES];let manifest=[20;MANIFEST];let frame=vec![30;19620];
        send_intent(&mut w,&input).unwrap();assert_eq!(w.writes,1);
        send_world(&mut w,&manifest,&frame).unwrap();assert_eq!(w.writes,2);
        let mut bytes=w.bytes.as_slice();
        assert_eq!(receive(&mut bytes).unwrap(),Message::Intent(input));
        assert_eq!(receive(&mut bytes).unwrap(),Message::World{manifest:manifest.to_vec(),frame});
        assert!(bytes.is_empty());
    }
    #[test]
    fn frame_bounds_and_stream_truncations(){
        let mut buffer=Vec::new();let input=[7;BYTES];let manifest=vec![3;MANIFEST];let frame=vec![4;100];
        send_intent(&mut buffer,&input).unwrap();send_world(&mut buffer,&manifest,&frame).unwrap();
        let mut read=buffer.as_slice();
        assert_eq!(receive(&mut read).unwrap(),Message::Intent(input));
        assert_eq!(receive(&mut read).unwrap(),Message::World{manifest,frame});assert!(receive(&mut read).is_err());
        for n in 0..HEADER+BYTES{assert!(receive(&mut &buffer[..n]).is_err());}
        let data=header(2,MANIFEST+MAX_BYTES+1);assert_eq!(receive(&mut data.as_slice()).unwrap_err().kind(),io::ErrorKind::InvalidData);
        assert!(send_world(&mut Vec::new(),&[0;MANIFEST],&[0;25]).is_err());
    }

    #[test]
    #[ignore="explicit owner permission needed; local TCP only"]
    fn native_two_games_loopback_tcp(){
        assert_eq!(std::env::var_os("SOULFU_TEST_LOCAL_COOP").as_deref(),Some(std::ffi::OsStr::new("1")));
        use std::net::{TcpListener,TcpStream,Ipv4Addr,SocketAddrV4};
        use std::time::Duration;
        let listener=TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST,0)).unwrap();
        let addr=listener.local_addr().unwrap();assert!(addr.ip().is_loopback());
        let client=TcpStream::connect_timeout(&addr,Duration::from_secs(2)).unwrap();
        let(server,peer)=listener.accept().unwrap();assert!(peer.ip().is_loopback());
        drop(listener);
        for s in [&client,&server]{s.set_nodelay(true).unwrap();s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();s.set_write_timeout(Some(Duration::from_secs(3))).unwrap();}
        native_game_exchange(client,server,1,1);
    }

    // Transport is already established; the native host exclusively simulates.
    trait TestStream:Read+Write{fn begin_frame(&mut self){}}
    impl TestStream for std::net::TcpStream{}
    impl TestStream for crate::network::secure_lobby::GuestStream{fn begin_frame(&mut self){self.sock.reset_deadline();}}
    impl TestStream for crate::network::secure_lobby::HostStream{fn begin_frame(&mut self){self.sock.reset_deadline();}}
    fn native_game_exchange(mut client:impl TestStream,mut server:impl TestStream,admission_player:usize,admission_generation:u64){
        let mut host=TestRoom::new();
        let local=host.spawn_player([0.,-8.],0);let remote=host.spawn_player([8.,0.],0);
        host.mem.set_u16(LOCAL_PLAYER_CHARACTER,local.number());host.reserve_remote_for_test(1,remote);
        host.call("MAPGEN.SETUP",&[]);
        let stairs=host.file("TOWNST0",SDF_FILE_IS_SRF)as i32;
        let room=(0..host.map.num_map_room as i32).find(|&i|host.map_get(i,MAP_ROOM_SRF)==Some(stairs)).unwrap();
        host.call("MAPGEN.SETCURRENTROOM",&[room]);
        host.network_track_existing_entities_for_test();host.network_publish_world_frame();
        let permit=host.network_test_permit(admission_player,admission_generation);
        let mut guest=TestRoom::new();
        guest.network.guest_projection=Some(crate::network::world_frame_r8::Projection::default());
        let(m,f)=host.network_world_bytes().unwrap();
        client.begin_frame();server.begin_frame();send_world(&mut server,m,f).unwrap();
        let Message::World{manifest,frame}=receive(&mut client).unwrap()else{panic!("world")};
        assert!(guest.network_receive_guest_frame(&manifest,&frame));
        guest.input.player_device_type[0]=PLAYER_DEVICE_KEYBOARD;guest.input.mouse_keyboard_profile[0]=true;
        guest.display.map_side_xy=[1.,0.];guest.input.key_down[SCANCODE_D]=true;
        let start=guest.network_guest_focus(1).unwrap();
        for _ in 0..21{
            guest.network_sample_guest_input();
            client.begin_frame();server.begin_frame();send_intent(&mut client,&guest.network_take_guest_intent().unwrap()).unwrap();
            let Message::Intent(bytes)=receive(&mut server).unwrap()else{panic!("intent")};
            assert!(host.network_receive_native_intent(permit,&bytes));
            host.character_local_player_control();host.run(1);host.network_publish_world_frame();
            if host.engine.main_game_frame.is_multiple_of(3){
                let(m,f)=host.network_world_bytes().unwrap();send_world(&mut server,m,f).unwrap();
                let Message::World{manifest,frame}=receive(&mut client).unwrap()else{panic!("world")};
                assert!(guest.network_receive_guest_frame(&manifest,&frame));
            }
        }
        let end=guest.network_guest_focus(1).unwrap();
        assert_ne!(start,end,"real TCP input must update guest position");
        assert_eq!(guest.engine.main_game_frame,0);
        println!("Real loopback stream, guest position {:?} -> {:?}, native host only",start,end);
    }

    #[test]
    #[ignore="explicit owner permission needed; local TLS only"]
    fn native_two_games_loopback_tls(){
        assert_eq!(std::env::var_os("SOULFU_TEST_LOCAL_COOP").as_deref(),Some(std::ffi::OsStr::new("1")));
        use std::net::{TcpListener,TcpStream,Ipv4Addr,SocketAddrV4};
        use std::time::Duration;
        use crate::network::secure_lobby::{SecureLobby,Invitation,build_identity,accept_guest,join_guest};
        use crate::network::private_lobby::Lobby;
        let identity=build_identity(&std::env::current_exe().unwrap(),std::path::Path::new(crate::world::test_room::archive())).unwrap();
        let(security,invitation)=SecureLobby::new().unwrap();
        let secret=invitation.encode();
        let mut lobby=Lobby::new(identity);
        let mut mismatched=identity;mismatched.archive[0]^=1;
        let connect=|lobby:&mut Lobby,offer| {
            let listener=TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST,0)).unwrap();
            let addr=listener.local_addr().unwrap();assert!(addr.ip().is_loopback());
            let decoded=Invitation::decode(&secret).unwrap();
            let client=std::thread::spawn(move||{
                let s=TcpStream::connect_timeout(&addr,Duration::from_secs(3)).unwrap();
                s.set_nodelay(true).unwrap();s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();s.set_write_timeout(Some(Duration::from_secs(3))).unwrap();
                join_guest(&decoded,offer,s)
            });
            let(s,peer)=listener.accept().unwrap();assert!(peer.ip().is_loopback());drop(listener);
            s.set_nodelay(true).unwrap();s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();s.set_write_timeout(Some(Duration::from_secs(3))).unwrap();
            let result=accept_guest(&security,lobby,s);
            (client.join().unwrap(),result)
        };
        let(bad_client,bad_server)=connect(&mut lobby,mismatched);
        assert!(bad_client.is_err());assert!(bad_server.is_err());
        let(client,server)=connect(&mut lobby,identity);
        let(client,admission)=client.unwrap();let(server,peer,host_admission)=server.unwrap();
        assert_eq!(admission,host_admission);
        assert_eq!(admission.player,1);
        assert_eq!(admission.generation,1);
        native_game_exchange(client,server,admission.player,admission.generation);
        assert!(lobby.disconnect(peer,admission.generation));
        let(client,server)=connect(&mut lobby,identity);
        let(_,resumed)=client.unwrap();let(_,peer2,host_resumed)=server.unwrap();
        assert_eq!(peer,peer2);assert_eq!(resumed,host_resumed);
        assert!(resumed.generation>admission.generation);
        assert_eq!(resumed.player,admission.player);
        assert!(lobby.disconnect(peer,resumed.generation));
        println!("TLS 1.3 loopback: incompatible archive rejected, native movement received, reconnect reserved same hero with newer generation");
    }
}