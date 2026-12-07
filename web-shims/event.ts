/**
 * Browser stand-in for `@tauri-apps/api/event`.
 *
 * One shared WebSocket to `/api/events` carries every backend event. The
 * backend pushes a resync burst on every (re)connect, so a dropped socket
 * heals itself without any replay logic here.
 *
 * `listen` resolves as soon as the handler is registered — never on socket
 * state — because `bindRuntimeEvents` subscribes to ~55 events with
 * `Promise.allSettled` and a single rejection fails application startup.
 */

import { ensureToken } from './token';

const SUBPROTOCOL = 'vrcx0.web.v1';
const RECONNECT_BASE_MS = 500;
const RECONNECT_MAX_MS = 30_000;
const MAX_BACKOFF_STEPS = 6;
const RESYNC_REQUEST = JSON.stringify({ type: 'resync' });
const RESYNC_DEBOUNCE_MS = 30;

export type UnlistenFn = () => void;

export interface Event<T> {
    event: string;
    id: number;
    payload: T;
}

type Handler = (event: Event<unknown>) => void;

const handlers = new Map<string, Set<Handler>>();
let socket: WebSocket | null = null;
let starting = false;
let backoffStep = 0;
let nextId = 0;

function endpoint(): string {
    const url = new URL('/api/events', window.location.href);
    url.protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
    return url.toString();
}

function dispatch(name: string, payload: unknown): void {
    const bucket = handlers.get(name);
    if (!bucket) {
        return;
    }
    const envelope: Event<unknown> = { event: name, id: nextId++, payload };
    // Snapshot: a handler may unsubscribe itself (or every handler) while the
    // loop runs, and the new registrations must not see this event.
    for (const handler of Array.from(bucket)) {
        try {
            handler(envelope);
        } catch (error) {
            console.error('web event handler failed', name, error);
        }
    }
}

function onMessage(message: MessageEvent): void {
    if (typeof message.data !== 'string') {
        return;
    }
    let frame: unknown;
    try {
        frame = JSON.parse(message.data);
    } catch {
        return;
    }
    if (!frame || typeof frame !== 'object' || Array.isArray(frame)) {
        return;
    }
    const { event, payload } = frame as { event?: unknown; payload?: unknown };
    if (typeof event !== 'string') {
        return;
    }
    dispatch(event, payload);
}

let resyncTimer: number | null = null;

/**
 * Ask the backend to replay its resync burst.
 *
 * The socket is opened by whichever caller registers the first listener, which
 * may be long before `bindRuntimeEvents` has registered all ~55 handlers. Frames
 * that arrive before their bucket exists are dropped, so the burst has to be
 * requested again once the handlers are in place. Debounced so a burst of
 * registrations costs one request.
 */
function requestResync(): void {
    if (resyncTimer !== null) {
        return;
    }
    resyncTimer = window.setTimeout(() => {
        resyncTimer = null;
        const current = socket;
        if (!current || current.readyState !== WebSocket.OPEN) {
            return;
        }
        try {
            current.send(RESYNC_REQUEST);
        } catch {
            // The close handler owns reconnection.
        }
    }, RESYNC_DEBOUNCE_MS);
}

function scheduleReconnect(): void {
    if (handlers.size === 0) {
        return;
    }
    const delay = Math.min(
        RECONNECT_MAX_MS,
        RECONNECT_BASE_MS * 2 ** backoffStep
    );
    backoffStep = Math.min(backoffStep + 1, MAX_BACKOFF_STEPS);
    window.setTimeout(() => {
        void connect();
    }, delay);
}

async function connect(): Promise<void> {
    if (starting) {
        return;
    }
    if (socket && socket.readyState !== WebSocket.CLOSED) {
        return;
    }
    starting = true;
    try {
        await ensureToken();
        if (handlers.size === 0) {
            return;
        }
        const next = new WebSocket(endpoint(), [SUBPROTOCOL]);
        socket = next;
        next.addEventListener('open', () => {
            backoffStep = 0;
            requestResync();
        });
        next.addEventListener('message', onMessage);
        next.addEventListener('error', () => {
            // The close handler owns reconnection.
        });
        next.addEventListener('close', () => {
            if (socket === next) {
                socket = null;
            }
            scheduleReconnect();
        });
    } finally {
        starting = false;
    }
}

export async function listen<T>(
    event: string,
    handler: (event: Event<T>) => void
): Promise<UnlistenFn> {
    let bucket = handlers.get(event);
    if (!bucket) {
        bucket = new Set<Handler>();
        handlers.set(event, bucket);
        // A brand new event name may have missed the burst that was sent when
        // the socket opened, so ask for it again.
        requestResync();
    }
    const registered = handler as Handler;
    bucket.add(registered);
    void connect();

    return () => {
        bucket.delete(registered);
        if (bucket.size === 0) {
            handlers.delete(event);
        }
    };
}
