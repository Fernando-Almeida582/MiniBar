let port = null, latest = null;
const sessions = new Map();
const keyOf = track => `${track.tabID}:${track.frameID}`;
function connect() {
  if (port) return;
  try {
    port = chrome.runtime.connectNative('br.com.fhcalmeida.minibar');
    port.onDisconnect.addListener(() => {port=null;});
    port.onMessage.addListener(async message => {
      const c = message.command;
      if (!c || !Number.isInteger(c.tabID)) return;
      try {
        if (c.action === 'open') {
          const tab=await chrome.tabs.get(c.tabID);
          await chrome.tabs.update(c.tabID,{active:true});
          const window = await chrome.windows.get(tab.windowId);
          await chrome.windows.update(tab.windowId, window.state === 'minimized'
            ? {state:'normal',focused:true} : {focused:true});
        } else await chrome.tabs.sendMessage(c.tabID,{type:'command',...c},{frameId:latest?.frameID || 0});
      } catch (_) { /* Tab or frame was closed. */ }
    });
  } catch (_) {port=null;}
}
chrome.runtime.onMessage.addListener((message,sender) => {
  if (message.type !== 'track' || !sender.tab || !message.track) return;
  const track = {...message.track,tabID:sender.tab.id,frameID:sender.frameId || 0};
  const now = Date.now()/1000;
  for (const [key, session] of sessions) {
    if (now - session.updated > 5) sessions.delete(key);
  }
  const key = keyOf(track);
  const started = track.playing && !sessions.get(key)?.playing;
  sessions.set(key, track);
  const retained = latest && sessions.get(keyOf(latest));
  latest = started ? track : retained?.playing ? retained
    : [...sessions.values()].find(session => session.playing) || retained || track;
  connect();
  if (port && latest) {try{port.postMessage(latest);}catch(_){port=null;}}
});
