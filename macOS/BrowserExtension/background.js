let port = null, latest = null;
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
  if (!latest || track.playing || latest.tabID === track.tabID || Date.now()/1000-latest.updated>5) latest=track;
  connect();
  if (port && latest) {try{port.postMessage(latest);}catch(_){port=null;}}
});
