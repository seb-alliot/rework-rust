// The service worker (`/sw.js`): the notifications shown by the system, which it opens
// even once the tab is closed, and the widget of Windows.
navigator.serviceWorker?.register('/sw.js').catch(() => {});
