// Retire the old game worker on the main domain. Leave saves, open tabs
// and the separate /previous/ game worker alone.
self.addEventListener('install', event => event.waitUntil(self.skipWaiting()));
self.addEventListener('activate', event => event.waitUntil(self.registration.unregister()));
