// Runs before page scripts, in the page's main world. Keeps the site's own handlers.
(() => {
  const session = navigator.mediaSession;
  if (!session) return;
  const handlers = new Map();
  const original = session.setActionHandler.bind(session);
  session.setActionHandler = (action, handler) => {
    original(action, handler);
    if (typeof handler === 'function') handlers.set(action, handler);
    else handlers.delete(action);
  };
  window.addEventListener('minibar-media-command', event => {
    try {
      const command=JSON.parse(event.detail);
      const mapping={next:'nexttrack',previous:'previoustrack',seek:'seekto',play:'play',pause:'pause'};
      const action=mapping[command.action], handler=handlers.get(action);
      if (!handler) return;
      handler({action,seekTime:command.position,fastSeek:false});
      event.preventDefault();
    } catch (_) { /* Fall back to HTML media controls. */ }
  });
})();
