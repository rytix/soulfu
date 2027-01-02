// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Dedicated I/O for an admitted private connection. The game thread never
//! waits for TCP and keeps at most one pending message per direction.
#![allow(dead_code)]
use std::{collections::VecDeque,io,net::{Shutdown,TcpStream},sync::{Arc,Mutex,atomic::{AtomicBool,Ordering}},thread,time::{Duration,Instant}};
use super::{coop_stream::{self,Message},native_intent::BYTES,secure_lobby::{HostStream,GuestStream},world_frame_r8::MAX_BYTES};
struct Latest<T>(Mutex<Option<T>>);
impl<T> Default for Latest<T>{fn default()->Self{Self(Mutex::new(None))}}
impl<T> Latest<T>{
    fn offer(&self,value:T)->bool{if let Ok(mut slot)=self.0.try_lock(){*slot=Some(value);true}else{false}}
    fn take(&self)->Option<T>{self.0.try_lock().ok()?.take()}
    fn offer_empty(&self,value:T)->bool{if let Ok(mut slot)=self.0.try_lock(){if slot.is_none(){*slot=Some(value);return true;}}false}
    fn publish(&self,value:T)->io::Result<()>{*self.0.lock().map_err(|_|io::Error::other("cooperative mailbox poisoned"))?=Some(value);Ok(())}
}
// Unlike world snapshots, input messages cannot be overwritten. Keep them in
// arrival order, and disconnect rather than accumulate delayed commands.
const MAX_PENDING_INPUT:usize=8;
#[derive(Default)]
struct IntentQueue(Mutex<VecDeque<[u8;BYTES]>>);
impl IntentQueue{
    fn push(&self,input:[u8;BYTES])->io::Result<()>{
        let mut queue=self.0.lock().map_err(|_|io::Error::other("cooperative input queue poisoned"))?;
        if queue.len()>=MAX_PENDING_INPUT{return Err(io::Error::other("cooperative input queue full"));}
        queue.push_back(input);Ok(())
    }
    fn take(&self)->Option<[u8;BYTES]>{self.0.try_lock().ok()?.pop_front()}
}
struct Shared{to_wire:Latest<Message>,from_wire:Latest<Message>,intents:IntentQueue,stop:AtomicBool,alive:AtomicBool}
impl Default for Shared{
    fn default()->Self{Self{to_wire:Latest::default(),from_wire:Latest::default(),intents:IntentQueue::default(),stop:AtomicBool::new(false),alive:AtomicBool::new(true)}}
}
struct Worker{shared:Arc<Shared>,shutdown:TcpStream}
struct WorkerExit{shared:Arc<Shared>,socket:TcpStream}
impl Drop for WorkerExit{fn drop(&mut self){let _=self.socket.shutdown(Shutdown::Both);self.shared.alive.store(false,Ordering::Release);}}
impl Worker{
    fn launch(shutdown:TcpStream,run:impl FnOnce(&Shared)->io::Result<()>+Send+'static)->io::Result<Self>{
        let shared=Arc::new(Shared::default());let state=shared.clone();let close=shutdown.try_clone()?;
        thread::Builder::new().name("soulfu-coop-io".into()).spawn(move||{
            let _exit=WorkerExit{shared:state.clone(),socket:close};let _=run(&state);
        })?;
        Ok(Self{shared,shutdown})
    }
    fn alive(&self)->bool{self.shared.alive.load(Ordering::Acquire)}
}
impl Drop for Worker{
    fn drop(&mut self){self.shared.stop.store(true,Ordering::Release);let _=self.shutdown.shutdown(Shutdown::Both);}
}
fn wrong_direction()->io::Error{io::Error::new(io::ErrorKind::InvalidData,"wrong cooperative message direction")}
const INTERVAL:Duration=Duration::from_millis(20); // 50 Hz maximum; snapshots remain authoritative at 20 Hz.
pub(super) struct HostWorker(Worker);
impl HostWorker{
    pub(super) fn start(mut stream:HostStream)->io::Result<Self>{
        let shutdown=stream.sock.shutdown_handle()?;
        Worker::launch(shutdown,move|shared|{
            while !shared.stop.load(Ordering::Acquire){
                stream.sock.reset_deadline();
                match coop_stream::receive(&mut stream)?{
                    Message::Intent(input)=>shared.intents.push(input)?,
                    Message::Poll=>{},_=>return Err(wrong_direction()),
                }
                match shared.to_wire.take(){
                    Some(Message::World{manifest,frame})=>coop_stream::send_world(&mut stream,&manifest,&frame)?,
                    None=>coop_stream::send_idle(&mut stream)?,_=>return Err(wrong_direction()),
                }
                // The blocking read already waits for the next paced guest request.
            }
            Ok(())
        }).map(Self)
    }
    pub(super) fn offer_world(&self,manifest:&[u8],frame:&[u8])->bool{
        manifest.len()==super::world_frame_r8::MANIFEST_BYTES&&(26..=MAX_BYTES).contains(&frame.len())&&self.0.alive()&&self.0.shared.to_wire.offer(Message::World{manifest:manifest.to_vec(),frame:frame.to_vec()})
    }
    pub(super) fn take_intent(&self)->Option<[u8;BYTES]>{
        if !self.0.alive(){return None;}
        self.0.shared.intents.take()
    }
    pub(super) fn alive(&self)->bool{self.0.alive()}
}
pub(super) struct GuestWorker(Worker);
impl GuestWorker{
    pub(super) fn start(mut stream:GuestStream)->io::Result<Self>{
        let shutdown=stream.sock.shutdown_handle()?;
        Worker::launch(shutdown,move|shared|{
            while !shared.stop.load(Ordering::Acquire){
                let started=Instant::now();stream.sock.reset_deadline();
                match shared.to_wire.take(){
                    Some(Message::Intent(input))=>coop_stream::send_intent(&mut stream,&input)?,
                    None=>coop_stream::send_poll(&mut stream)?,_=>return Err(wrong_direction()),
                }
                match coop_stream::receive(&mut stream)?{
                    world@Message::World{..}=>shared.from_wire.publish(world)?,
                    Message::Idle=>{},_=>return Err(wrong_direction()),
                }
                thread::sleep(INTERVAL.saturating_sub(started.elapsed()));
            }
            Ok(())
        }).map(Self)
    }
    pub(super) fn offer_intent(&self,input:[u8;BYTES])->bool{self.0.alive()&&self.0.shared.to_wire.offer_empty(Message::Intent(input))}
    pub(super) fn take_world(&self)->Option<(Vec<u8>,Vec<u8>)>{
        if !self.0.alive(){return None;}
        match self.0.shared.from_wire.take()?{Message::World{manifest,frame}=>Some((manifest,frame)),_=>None}
    }
    pub(super) fn alive(&self)->bool{self.0.alive()}
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::network::{private_lobby::{Lobby,BuildIdentity},secure_lobby::{SecureLobby,Invitation,accept_guest,join_guest}};
    #[test]
    fn ordered_input_queue_never_overwrites_and_fails_closed_at_capacity(){
        let queue=IntentQueue::default();
        for n in 0..MAX_PENDING_INPUT{queue.push([n as u8;BYTES]).unwrap();}
        assert!(queue.push([255;BYTES]).is_err());
        for n in 0..MAX_PENDING_INPUT{assert_eq!(queue.take(),Some([n as u8;BYTES]));}
        assert!(queue.take().is_none());
    }
    #[test]
    fn latest_mailbox_drops_old_value(){
        let mailbox=Latest::default();for n in 0..10000{assert!(mailbox.offer(n));}
        assert_eq!(mailbox.take(),Some(9999));assert_eq!(mailbox.take(),None);
    }
    #[test]
    #[ignore="explicit owner permission needed; local TLS only"]
    fn tls_worker_bounded_exchange_and_shutdown(){
        assert_eq!(std::env::var_os("SOULFU_TEST_LOCAL_COOP").as_deref(),Some(std::ffi::OsStr::new("1")));
        use std::net::{TcpListener,Ipv4Addr,SocketAddrV4};
        let id=BuildIdentity{executable:[1;32],archive:[2;32]};
        let(security,invite)=SecureLobby::new().unwrap();let bytes=invite.encode();
        let listener=TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST,0)).unwrap();
        let addr=listener.local_addr().unwrap();assert!(addr.ip().is_loopback());
        let client=thread::spawn(move||{
            let socket=TcpStream::connect_timeout(&addr,Duration::from_secs(2)).unwrap();socket.set_nodelay(true).unwrap();
            join_guest(&Invitation::decode(&bytes).unwrap(),id,socket).unwrap().0
        });
        let(socket,peer)=listener.accept().unwrap();assert!(peer.ip().is_loopback());drop(listener);
        socket.set_nodelay(true).unwrap();
        let(server,_,_)=accept_guest(&security,&mut Lobby::new(id),socket).unwrap();
        let host=HostWorker::start(server).unwrap();let guest=GuestWorker::start(client.join().unwrap()).unwrap();
        let until=Instant::now()+Duration::from_secs(2);let mut got_input=false;let mut got_world=false;
        while Instant::now()<until&&(!got_input||!got_world){
            host.offer_world(&[7;super::super::world_frame_r8::MANIFEST_BYTES],&[8;100]);guest.offer_intent([4;BYTES]);
            got_input|=host.take_intent()==Some([4;BYTES]);got_world|=guest.take_world()==Some((vec![7;super::super::world_frame_r8::MANIFEST_BYTES],vec![8;100]));
            thread::sleep(Duration::from_millis(5));
        }
        assert!(got_input&&got_world);assert!(host.alive()&&guest.alive());drop(guest);
        let until=Instant::now()+Duration::from_secs(2);
        while host.alive()&&Instant::now()<until{thread::sleep(Duration::from_millis(5));}
        assert!(!host.alive());assert!(host.take_intent().is_none());
        println!("TLS worker exchanges both directions with bounded one-value mailboxes; disconnect wakes peer");
    }
}