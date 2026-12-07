/**
 * Access-token bootstrap for the web host.
 *
 * `/api/*` and `/media/*` are protected by a shared bearer token. `fetch` can
 * send an `Authorization` header, but `<img src>` and the WebSocket handshake
 * cannot, so the token is mirrored into a cookie the backend also accepts for
 * read-only GETs.
 *
 * The host may also be started without a token (`/api/health` reports
 * `requiresToken: false`), in which case nothing is stored and no prompt
 * appears.
 */

import { webStrings } from './webStrings';

const STORAGE_KEY = 'vrcx0.web.token';
const COOKIE_NAME = 'vrcx0_web_token';
const QUERY_KEY = 'token';
const PROBE_COMMAND = 'app__get_host_capabilities';

/** The backend trims the value, so only line breaks are impossible to send. */
const UNSENDABLE = /[\r\n]/;

export type TokenVerifyOutcome = 'ok' | 'unauthorized' | 'error';

/** Whether the host expects a token at all; `null` while it is unknown. */
let authRequired: boolean | null = null;
/** The interface language the host has configured; `null` while unknown. */
let hostLanguage: string | null = null;
let healthProbe: Promise<boolean> | null = null;

/** True when the typed value cannot be a token, e.g. it spans several lines. */
export function isPlausibleToken(value: string): boolean {
    return value.length > 0 && !UNSENDABLE.test(value);
}

let active: string | null = null;
let pending: Promise<string> | null = null;

function readQueryToken(): string | null {
    try {
        const params = new URLSearchParams(window.location.search);
        return params.get(QUERY_KEY)?.trim() || null;
    } catch {
        return null;
    }
}

function readStoredToken(): string | null {
    try {
        return window.localStorage.getItem(STORAGE_KEY)?.trim() || null;
    } catch {
        return null;
    }
}

function writeCookie(token: string): void {
    const secure = window.location.protocol === 'https:' ? '; Secure' : '';
    document.cookie = `${COOKIE_NAME}=${encodeURIComponent(token)}; path=/; SameSite=Strict${secure}`;
}

/** Store the token for later visits and mirror it into the cookie. */
export function adoptToken(token: string): void {
    active = token;
    try {
        window.localStorage.setItem(STORAGE_KEY, token);
    } catch {
        // Private windows may refuse storage; the cookie alone is enough.
    }
    writeCookie(token);
}

/** Drop a rejected token so the next request prompts again. */
export function forgetToken(): void {
    active = null;
    try {
        window.localStorage.removeItem(STORAGE_KEY);
    } catch {
        // Nothing to clear when storage is unavailable.
    }
    document.cookie = `${COOKIE_NAME}=; path=/; Max-Age=0; SameSite=Strict`;
}

/** The token in use, adopting `?token=` or a stored one on first call. */
export function currentToken(): string | null {
    if (active) {
        return active;
    }
    const candidate = readQueryToken() ?? readStoredToken();
    if (!candidate || !isPlausibleToken(candidate)) {
        return null;
    }
    adoptToken(candidate);
    return active;
}

/**
 * Reads `/api/health` once: whether a token is required, and which interface
 * language the host has configured. Never throws; assumes a token is required.
 */
export async function probeHost(): Promise<boolean> {
    if (authRequired !== null) {
        return authRequired;
    }
    healthProbe ??= (async () => {
        try {
            const response = await fetch('/api/health', {
                credentials: 'same-origin'
            });
            if (!response.ok) {
                return true;
            }
            const body = (await response.json()) as {
                requiresToken?: unknown;
                language?: unknown;
            };
            if (typeof body.language === 'string' && body.language.trim()) {
                hostLanguage = body.language.trim();
            }
            return body.requiresToken !== false;
        } catch {
            return true;
        } finally {
            healthProbe = null;
        }
    })();
    const required = await healthProbe;
    authRequired = required;
    return required;
}

/**
 * Forgets what `/api/health` reported, so the next call reads it again.
 *
 * Needed after a token rotation: the cached "host requires a token" answer is
 * stale once the host has been turned open (or back).
 */
export function resetHostProbe(): void {
    authRequired = null;
    hostLanguage = null;
}

/** Ask the host whether it expects a token. Never throws; assumes yes. */
export async function probeAuthRequired(): Promise<boolean> {
    return probeHost();
}

/** Whether the host is running without a token. */
export async function isHostOpen(): Promise<boolean> {
    return !(await probeHost());
}

/**
 * The language for the web-only surfaces: the configured one, then the one the
 * running app has applied, then the browser's.
 */
function promptLanguage(): string {
    return (
        hostLanguage ||
        document.documentElement.lang ||
        navigator.language ||
        'en'
    );
}

/**
 * The token to authenticate with, prompting for one when the host requires it
 * and none is known. An open host resolves to the empty string.
 */
export function ensureToken(): Promise<string> {
    const existing = currentToken();
    if (existing) {
        return Promise.resolve(existing);
    }
    pending ??= (async () => {
        if (!(await probeAuthRequired())) {
            return '';
        }
        return askForToken();
    })().finally(() => {
        pending = null;
    });
    return pending;
}

/** Ask the host whether `token` is accepted. Never throws. */
export async function verifyToken(token: string): Promise<TokenVerifyOutcome> {
    try {
        const response = await fetch('/api/command', {
            method: 'POST',
            headers: {
                'content-type': 'application/json',
                authorization: `Bearer ${token}`
            },
            body: JSON.stringify({ command: PROBE_COMMAND, args: {} })
        });
        if (response.ok) {
            return 'ok';
        }
        return response.status === 401 ? 'unauthorized' : 'error';
    } catch {
        return 'error';
    }
}

function askForToken(): Promise<string> {
    return new Promise((resolve) => {
        const overlay = document.createElement('div');
        overlay.setAttribute('role', 'dialog');
        overlay.setAttribute('aria-modal', 'true');
        overlay.style.cssText = [
            'position:fixed',
            'inset:0',
            'z-index:2147483647',
            'display:flex',
            'align-items:center',
            'justify-content:center',
            'background:#0b0b0f',
            'font-family:system-ui,sans-serif'
        ].join(';');

        const form = document.createElement('form');
        form.style.cssText = [
            'display:flex',
            'flex-direction:column',
            'gap:12px',
            'width:min(420px,calc(100vw - 48px))',
            'padding:24px',
            'border:1px solid #2a2a35',
            'border-radius:8px',
            'background:#15151c',
            'color:#e5e5ef'
        ].join(';');

        const title = document.createElement('h1');
        title.style.cssText = 'margin:0;font-size:16px;font-weight:600';

        const hint = document.createElement('p');
        hint.style.cssText = 'margin:0;font-size:13px;color:#a1a1b5';

        const input = document.createElement('input');
        input.type = 'password';
        input.name = 'token';
        input.autocomplete = 'off';
        input.spellcheck = false;
        input.style.cssText = [
            'padding:8px 10px',
            'border:1px solid #2a2a35',
            'border-radius:6px',
            'background:#0b0b0f',
            'color:inherit',
            'font-family:ui-monospace,monospace',
            'font-size:13px'
        ].join(';');

        const error = document.createElement('p');
        error.setAttribute('role', 'alert');
        error.style.cssText =
            'margin:0;min-height:16px;font-size:12px;color:#f87171';

        const button = document.createElement('button');
        button.type = 'submit';
        button.style.cssText = [
            'padding:8px 12px',
            'border:0',
            'border-radius:6px',
            'background:#4f46e5',
            'color:#fff',
            'font-size:13px',
            'cursor:pointer'
        ].join(';');

        form.append(title, hint, input, error, button);
        overlay.append(form);
        (document.body ?? document.documentElement).append(overlay);
        input.focus();

        // The prompt usually appears before the app has booted (the first
        // invoke gets a 401), so `<html lang>` is still empty then. The host's
        // configured language is known from `/api/health`; the observer covers
        // the case where the app boots anyway and applies a different one.
        let strings = webStrings(promptLanguage());
        let failure: 'rejected' | 'unreachable' | null = null;

        function render() {
            title.textContent = strings.overlayTitle;
            hint.textContent = strings.overlayHint;
            button.textContent = strings.unlock;
            if (failure === 'rejected') {
                error.textContent = strings.rejected;
            } else if (failure === 'unreachable') {
                error.textContent = strings.unreachable;
            }
        }
        render();

        const observer = new MutationObserver(() => {
            const next = webStrings(
                document.documentElement.lang || promptLanguage()
            );
            if (next === strings) {
                return;
            }
            strings = next;
            render();
        });
        observer.observe(document.documentElement, {
            attributes: true,
            attributeFilter: ['lang']
        });

        form.addEventListener('submit', (event) => {
            event.preventDefault();
            const value = input.value.trim();
            if (!isPlausibleToken(value)) {
                failure = null;
                error.textContent = strings.invalidChars;
                return;
            }
            button.disabled = true;
            failure = null;
            error.textContent = '';
            void verifyToken(value).then((outcome) => {
                button.disabled = false;
                if (outcome === 'ok') {
                    observer.disconnect();
                    overlay.remove();
                    adoptToken(value);
                    resolve(value);
                    return;
                }
                failure =
                    outcome === 'unauthorized' ? 'rejected' : 'unreachable';
                error.textContent =
                    failure === 'rejected'
                        ? strings.rejected
                        : strings.unreachable;
                input.select();
            });
        });
    });
}
