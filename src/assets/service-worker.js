const CACHE_NAME = "oha-gui-shell-v1";
const APP_SHELL = [
    "/",
    "/manifest.webmanifest",
    "/favicon.svg",
    "/icons/history.svg",
    "/icons/cookie.svg",
    "/icons/settings.svg",
    "/icons/plus.svg",
    "/icons/panel-left.svg",
    "/icons/oha-icon-192.png",
    "/icons/oha-icon-512.png",
];

self.addEventListener("install", (event) => {
    event.waitUntil(
        caches
            .open(CACHE_NAME)
            .then((cache) => cache.addAll(APP_SHELL))
            .then(() => self.skipWaiting()),
    );
});

self.addEventListener("activate", (event) => {
    event.waitUntil(
        caches
            .keys()
            .then((keys) =>
                Promise.all(
                    keys
                        .filter(
                            (key) =>
                                key.startsWith("oha-gui-shell-") &&
                                key !== CACHE_NAME,
                        )
                        .map((key) => caches.delete(key)),
                ),
            )
            .then(() => self.clients.claim()),
    );
});

self.addEventListener("fetch", (event) => {
    const { request } = event;
    if (request.method !== "GET") return;

    const url = new URL(request.url);
    if (url.origin !== self.location.origin || !APP_SHELL.includes(url.pathname))
        return;

    event.respondWith(
        fetch(request)
            .then(async (response) => {
                if (response.ok) {
                    try {
                        const cache = await caches.open(CACHE_NAME);
                        await cache.put(request, response.clone());
                    } catch (error) {
                        console.error("Could not cache the Oha GUI app shell:", error);
                    }
                }
                return response;
            })
            .catch(async (error) => {
                const cached = await caches.match(request);
                if (cached) return cached;
                throw error;
            }),
    );
});
