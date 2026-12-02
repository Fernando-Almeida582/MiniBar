(() => {
  let selected = null;
  function media() {
    const all = [...document.querySelectorAll('video,audio')];
    return all.find(x => !x.paused && x.readyState > 0) || (selected?.isConnected ? selected : all.find(x => x.readyState > 0));
  }
  async function update() {
    const el = media();
    if (!el) return;
    selected = el;
    const metadata = navigator.mediaSession?.metadata;
    const art = metadata?.artwork?.find(x => x.src.startsWith('https://'))?.src || '';
    try {
      await chrome.runtime.sendMessage({type:'track', track:{source:'Browser',title:metadata?.title || document.title,artist:metadata?.artist || location.hostname,album:metadata?.album || '',duration:Number.isFinite(el.duration) ? el.duration : 0,position:el.currentTime || 0,playing:!el.paused,artwork:art,updated:Date.now()/1000}});
    } catch (_) { /* Extension reloaded or page closed. */ }
  }
  chrome.runtime.onMessage.addListener((message, sender, reply) => {
    const el = media();
    if (message.type !== 'command' || !el) return;
    try {
      const action=message.action === 'toggle' ? (el.paused ? 'play':'pause') : message.action;
      const handled=!window.dispatchEvent(new CustomEvent('minibar-media-command',{detail:JSON.stringify({...message,action}),cancelable:true}));
      if(handled){reply({ok:true});update();return;}
      if (message.action === 'toggle') { if (el.paused) el.play().catch(()=>{}); else el.pause(); }
      if (message.action === 'seek' && Number.isFinite(message.position)) el.currentTime = Math.max(0, Math.min(el.duration || 0, message.position));
      // Sites exposing native media controls can use their own next/previous buttons.
      const selectors = location.hostname.endsWith('youtube.com') ? {next:'.ytp-next-button',previous:'.ytp-prev-button'} : location.hostname === 'open.spotify.com' ? {next:'[data-testid="control-button-skip-forward"]',previous:'[data-testid="control-button-skip-back"]'} : {};
      if (selectors[message.action]) document.querySelector(selectors[message.action])?.click();
      reply({ok:true}); update();
    } catch(error) {reply({ok:false,error:String(error)});}
  });
  setInterval(update, 1000);
  for (const event of ['play', 'pause', 'seeked', 'loadedmetadata']) {
    document.addEventListener(event, update, true);
  }
})();
