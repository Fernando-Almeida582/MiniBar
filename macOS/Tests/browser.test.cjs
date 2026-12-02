const test = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const path = require('node:path');
const source = name => fs.readFileSync(path.join(__dirname,'../BrowserExtension',name),'utf8');
test('content bridge reports media metadata and controls play, pause and seek', async()=>{
  let listener,reported;const video={paused:true,readyState:4,duration:100,currentTime:12,isConnected:true,play(){this.paused=false;return Promise.resolve()},pause(){this.paused=true}};
  const context={document:{querySelectorAll:()=>[video],querySelector:()=>null,title:'Page',addEventListener(){}},location:{hostname:'example.com'},navigator:{mediaSession:{metadata:{title:'Song',artist:'Artist',album:'Album',artwork:[]}}},chrome:{runtime:{sendMessage:async m=>{reported=m},onMessage:{addListener(fn){listener=fn}}}},setInterval(){},window:{dispatchEvent:()=>true},CustomEvent:class {constructor(type,init){this.type=type;Object.assign(this,init)}}};
  vm.runInNewContext(source('content.js'),context);
  listener({type:'command',action:'toggle'},null,()=>{});await Promise.resolve();assert.equal(video.paused,false);assert.equal(reported.track.title,'Song');assert.equal(reported.track.source,'Browser');
  listener({type:'command',action:'seek',position:999},null,()=>{});assert.equal(video.currentTime,100);
  listener({type:'command',action:'toggle'},null,()=>{});assert.equal(video.paused,true);
});
test('page media session preserves site handlers and invokes nexttrack',()=>{
  let callback,seen=0,installed;
  const session={setActionHandler(action,handler){installed=handler}};
  vm.runInNewContext(source('media-session.js'),{navigator:{mediaSession:session},window:{addEventListener(type,fn){callback=fn}}});
  session.setActionHandler('nexttrack',()=>{seen++});assert.equal(typeof installed,'function');
  let prevented=false;callback({detail:JSON.stringify({action:'next'}),preventDefault(){prevented=true}});
  assert.equal(seen,1);assert.equal(prevented,true);
  session.setActionHandler('nexttrack',null);callback({detail:'{"action":"next"}',preventDefault(){throw Error('unexpected')}});assert.equal(seen,1);
});
test('background routes a native command to the selected media tab and frame',async()=>{
  let message,native,sent,posted,selected,focused;
  const port={onDisconnect:{addListener(){}},onMessage:{addListener(fn){native=fn}},postMessage(value){posted=value}};
  const chrome={runtime:{connectNative(){return port},onMessage:{addListener(fn){message=fn}}},tabs:{async sendMessage(...args){sent=args},async get(){return {windowId:3}},async update(...args){selected=args}},windows:{async get(){return {state:"minimized"}},async update(...args){focused=args}}};
  vm.runInNewContext(source('background.js'),{chrome});
  message({type:'track',track:{source:'Browser',playing:true,updated:Date.now()/1000}},{tab:{id:7},frameId:2});
  assert.equal(posted.tabID,7);await native({command:{action:'seek',tabID:7,position:45}});assert.equal(sent[0],7);assert.equal(sent[1].position,45);assert.equal(sent[2].frameId,2);
  await native({command:{action:"open",tabID:7}});
  assert.equal(selected[0],7);assert.equal(selected[1].active,true);
  assert.equal(focused[0],3);assert.equal(focused[1].state,"normal");assert.equal(focused[1].focused,true);
});

test('background keeps the last playing tab when it pauses',()=>{
  let message,posted;
  const port={onDisconnect:{addListener(){}},onMessage:{addListener(){}},postMessage(track){posted=track}};
  const chrome={runtime:{connectNative(){return port},onMessage:{addListener(fn){message=fn}}}};
  vm.runInNewContext(source('background.js'),{chrome});
  const report=(id,playing)=>message({type:'track',track:{source:'Browser',playing,updated:Date.now()/1000}},{tab:{id}});
  report(5,false);
  report(7,true);
  report(7,false);
  report(5,false);
  assert.equal(posted.tabID,7);
  assert.equal(posted.playing,false);
  report(5,true);
  assert.equal(posted.tabID,5);
  assert.equal(posted.playing,true);
});
