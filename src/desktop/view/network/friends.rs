//! Friend-only protocol. No recording paths, device grants or raw frame maps.
use super::*;
use anyhow::Result;
use buddy_net::{Transport,invites::Scope};
use serde::{Serialize,Deserialize};
use std::{collections::BTreeMap,path::PathBuf,sync::{Mutex,mpsc}};

const PROTOCOL:&[u8]=b"buddy/ravenswatch/friends/1";
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Sample {
    pub ms:u64,
    pub level:Option<u64>,
    pub chapter:Option<u64>,
    pub hp:Option<u64>,
    pub damage:Option<u64>,
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Perspective {
    pub hero:String,
    pub samples:Vec<Sample>,
    pub talents:Vec<String>,
    pub objects:Vec<(String,u64)>,
}
fn label(s:&str)->bool {
    !s.trim().is_empty() && s.len()<=96 && !s.chars().any(char::is_control)
}
impl Perspective {
    fn valid(&self)->bool {
        label(&self.hero) && (1..=121).contains(&self.samples.len())
        && self.samples.windows(2).all(|s|s[0].ms<=s[1].ms)
        && self.talents.len()<=32 && self.talents.iter().all(|s|label(s))
        && self.objects.len()<=64 && self.objects.iter().all(|(s,_)|label(s))
    }
    pub fn from_run(run:&Run,archive:bool)->Option<Self>{
        if run.save.is_some() || run.archived!=archive || run.frames.is_empty(){return None}
        let end=run.end();
        let last=run.at(end);
        let row=last.row(0)?;
        if last.party.len()<2 && !crate::coach::party(row)
            && !run.frames.iter().any(|f| f.party.len()>1){return None}
        let mut samples=vec![];
        let count=if archive {run.frames.len().min(121)} else {1};
        for i in 0..count {
            let at=if count==1{end}else{end.saturating_mul(i as u64)/(count-1) as u64};
            let f=run.at(at);
            if f.gap && i+1<count {continue}
            let r=f.row(0)?;
            samples.push(Sample{ms:f.ms,level:num(r,"level"),chapter:num(r,"chapter"),hp:num(r,"hp"),
                damage:r.get("damage").and_then(Value::as_f64).filter(|n|*n>=0.).map(|n|n.round() as u64)});
        }
        let p=Self{hero:hero(row).into(),samples,talents:review::talents(row).into_iter().map(|t|t.0).collect(),objects:review::stacks(row).into_iter().collect()};
        p.valid().then_some(p)
    }
}
#[derive(Default,Serialize,Deserialize,Clone)]
pub(super) struct Contact {
    pub name:String,
    pub receive_live:bool,
    pub receive_replay:bool,
    pub replay:Option<Perspective>,
    #[serde(skip)] pub live:Option<(Instant,Perspective)>,
}
#[derive(Copy,Clone,Serialize,Deserialize,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub(super) enum Feed {Live, Replay}
type Shares=BTreeMap<(String,Feed),(Instant,Perspective)>;
fn response(shares:&Shares,peer:&str,request:&[u8])->Vec<u8>{
    let value=serde_json::from_slice::<Feed>(request).ok().and_then(|feed|{
        let (since,p)=shares.get(&(peer.to_owned(),feed))?;
        (since.elapsed()<Duration::from_secs(if feed==Feed::Live{10}else{1800})).then_some(p)
    });
    serde_json::to_vec(&value).ok().filter(|v|v.len()<=30*1024).unwrap_or_else(||b"null".to_vec())
}
enum Command { Publish, Resolve(String), Read(String,Feed,u64) }
enum Event { Code(Option<Published>), Found(Option<String>), Received(String,Feed,u64,Option<Perspective>), Failed }
struct Worker {
    tx:mpsc::SyncSender<Command>,rx:mpsc::Receiver<Event>,shares:Arc<Mutex<Shares>>,
}
impl Worker {
    fn start(dir:PathBuf)->Self{
        let (tx,commands)=mpsc::sync_channel(64);
        let (events,rx)=mpsc::sync_channel(64);
        let shares=Arc::new(Mutex::new(Shares::new()));
        let copy=shares.clone();
        std::thread::spawn(move || {
            let result=(||->Result<()>{
                std::fs::create_dir_all(&dir)?;
                let rt=tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()?;
                let (net,mut incoming)=rt.block_on(Transport::open_protocol(&dir,PROTOCOL,"rw-friends"))?;
                rt.spawn(async move{
                    while let Some(req)=incoming.recv().await{
                        let bytes=response(&copy.lock().unwrap(),&req.peer,&req.bytes);
                        let _=req.reply.send(bytes);
                    }
                });
                while let Ok(cmd)=commands.recv(){
                    let net=net.clone();
                    let events=events.clone();
                    rt.spawn(async move{
                        let event=match cmd{
                            Command::Publish=>Event::Code(invites::publish(Scope::Friend,net.endpoint().secret_key()).await.ok()),
                            Command::Resolve(code)=>Event::Found(invites::resolve(Scope::Friend,&code).await.ok().filter(|id|*id!=net.local_id())),
                            Command::Read(id,feed,epoch)=>{
                                let reply=tokio::time::timeout(Duration::from_secs(8),buddy_net::request_json::<_,Option<Perspective>>(&net,&id,&feed)).await.ok().and_then(Result::ok).flatten().filter(|p|p.valid()&&(feed!=Feed::Live||p.samples.len()==1));
                                Event::Received(id,feed,epoch,reply)
                            }
                        };
                        let _=events.try_send(event);
                    });
                }
                rt.shutdown_background();
                Ok(())
            })();
            if result.is_err(){let _=events.try_send(Event::Failed);}
        });
        Self{tx,rx,shares}
    }
}
#[derive(Default)]
pub(in crate::desktop) struct Friends {
    worker:Option<Worker>,root:Option<PathBuf>,
    pub(super) contacts:BTreeMap<String,Contact>,
    pub(super) code:Option<Published>,pub(super) name:String,pub(super) input:String,
    pub(super) message:String,pub(super) pending:bool,
    pub(super) selected:Option<String>,
    pub(super) publishing:BTreeMap<String,(String,u64,i64)>,
    pub(super) offers:BTreeMap<String,Instant>,
    epoch:u64,next:Option<Instant>,busy:BTreeMap<(String,Feed),Instant>,
}
impl Friends {
    fn ensure_worker(&mut self)->Option<&Worker>{
        let dir=self.root.as_ref()?.clone();
        Some(self.worker.get_or_insert_with(||Worker::start(dir)))
    }
    pub(super) fn load(&mut self){
        if self.root.is_some(){return}
        let Ok(root)=crate::plugin::data_root() else{return};
        let root=root.join("friends");
        let p=root.join("contacts.json");
        if p.exists(){
            let Ok(saved)=std::fs::read(p).ok().and_then(|v|serde_json::from_slice::<BTreeMap<String,Contact>>(&v).ok()).ok_or(()) else {self.message="Cannot read contacts.".into();return};
            self.contacts=saved;
        }
        self.root=Some(root);
    }
    pub(super) fn save(&mut self){
        self.epoch+=1;
        self.busy.clear();
        self.next=None;
        let ok=self.root.as_ref().is_some_and(|root|std::fs::create_dir_all(root).is_ok() && serde_json::to_vec(&self.contacts).is_ok_and(|bytes|crate::library::atomic(&root.join("contacts.json"),&bytes).is_ok()));
        if !ok{self.message="Couldn’t save contacts.".into();}
    }
    pub(super) fn invite(&mut self,show:bool){
        if self.pending{return}
        let cmd=if show{Command::Publish}else{
            let Ok(code)=invites::normalize(&self.input) else {self.message="Enter a friend code.".into();return};
            if !label(&self.name){self.message="Enter a nickname.".into();return}
            Command::Resolve(code)
        };
        self.pending=self.ensure_worker().is_some_and(|w|w.tx.try_send(cmd).is_ok());
        self.message=if self.pending{"Connecting…"}else{"Couldn’t start sharing."}.into();
    }
    pub(super) fn stop(&mut self,id:&str,feed:Feed){
        if let Some(worker)=&self.worker{worker.shares.lock().unwrap().remove(&(id.into(),feed));}
        match feed{Feed::Live=>{self.publishing.remove(id);},Feed::Replay=>{self.offers.remove(id);}}
    }
    pub(super) fn share(&mut self,id:&str,feed:Feed,r:&Run){
        if !self.contacts.contains_key(id){return}
        let Some(p)=Perspective::from_run(r,feed==Feed::Replay) else {self.message="Select a co-op run in Run History.".into();return};
        let Some(w)=self.ensure_worker() else{return};
        w.shares.lock().unwrap().insert((id.into(),feed),(Instant::now(),p));
        match feed{
            Feed::Live=>{self.publishing.insert(id.into(),(r.id.clone(),r.offset,r.when.timestamp_millis()));}
            Feed::Replay=>{self.offers.insert(id.into(),Instant::now());}
        }
        self.message.clear();
    }
    pub(in crate::desktop) fn tick(&mut self,ctx:&Context,runs:&[Arc<Run>]){
        self.load();
        if self.next.is_none_or(|t|Instant::now()>=t){
            self.next=Some(Instant::now()+Duration::from_secs(3));
            for (id,key) in self.publishing.clone(){
                if let Some(run)=runs.iter().find(|r|r.id==key.0&&r.offset==key.1&&r.when.timestamp_millis()==key.2&&!r.archived){
                    self.share(&id,Feed::Live,run);
                }else{self.stop(&id,Feed::Live);}
            }
            self.offers.retain(|_,t|t.elapsed()<Duration::from_secs(1800));
            let mut reads=vec![];
            for (id,c) in &mut self.contacts {
                if c.live.as_ref().is_some_and(|(t,_)|t.elapsed()>Duration::from_secs(12)){c.live=None;}
                if c.receive_live{reads.push((id.clone(),Feed::Live));}
                if c.receive_replay{reads.push((id.clone(),Feed::Replay));}
            }
            for key in reads {
                if self.busy.get(&key).is_some_and(|t|t.elapsed().as_secs()<10){continue}
                let cmd=Command::Read(key.0.clone(),key.1,self.epoch);
                if self.ensure_worker().is_some_and(|w|w.tx.try_send(cmd).is_ok()){self.busy.insert(key,Instant::now());}
            }
        }
        if self.worker.is_none(){return}
        ctx.request_repaint_after(Duration::from_millis(if self.pending{200}else{1000}));
        while let Some(event)=self.worker.as_ref().and_then(|w|w.rx.try_recv().ok()){
            match event{
                Event::Failed=>{self.worker=None;self.pending=false;self.message="Friend connection unavailable.".into();}
                Event::Code(code)=>{self.pending=false;self.message=if code.is_some(){""}else{"Couldn’t publish code."}.into();self.code=code;}
                Event::Found(found)=>{
                    self.pending=false;
                    if let Some(id)=found{
                        self.contacts.entry(id.clone()).or_default().name=self.name.trim().to_owned();
                        self.name.clear();self.input.clear();self.selected=Some(id);self.message.clear();self.save();
                    }else{self.message="Check the friend code and try again.".into();}
                }
                Event::Received(id,feed,epoch,p)=>{
                    if epoch!=self.epoch{continue}
                    self.busy.remove(&(id.clone(),feed));
                    let Some(c)=self.contacts.get_mut(&id) else{continue};
                    if let Some(p)=p{
                        match feed{
                            Feed::Live if c.receive_live=>c.live=Some((Instant::now(),p)),
                            Feed::Replay if c.receive_replay&&c.replay.as_ref()!=Some(&p)=>{c.replay=Some(p);self.save();}
                            _=>{}
                        }
                    }
                }
            }
        }
    }
}
